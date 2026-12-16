use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StockQuoteView {
    pub symbol: String,
    pub name: String,
    pub exchange: String,
    pub price: f64,
    pub change: f64,
    pub change_percent: f64,
    pub open: Option<f64>,
    pub high: Option<f64>,
    pub low: Option<f64>,
    pub currency: String,
    pub sparkline: Vec<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StocksCache {
    pub symbols_key: String,
    pub fetched_at: u64,
    pub quotes: Vec<StockQuoteView>,
}

#[derive(Debug, Deserialize)]
struct YahooChartResponse {
    chart: YahooChartBody,
}

#[derive(Debug, Deserialize)]
struct YahooChartBody {
    result: Option<Vec<YahooChartResult>>,
}

#[derive(Debug, Deserialize)]
struct YahooChartResult {
    meta: YahooChartMeta,
    indicators: Option<YahooIndicators>,
}

#[derive(Debug, Deserialize)]
struct YahooChartMeta {
    symbol: Option<String>,
    #[serde(rename = "shortName")]
    short_name: Option<String>,
    #[serde(rename = "longName")]
    long_name: Option<String>,
    #[serde(rename = "exchangeName")]
    exchange_name: Option<String>,
    currency: Option<String>,
    #[serde(rename = "regularMarketPrice")]
    regular_market_price: Option<f64>,
    #[serde(rename = "chartPreviousClose")]
    chart_previous_close: Option<f64>,
    #[serde(rename = "previousClose")]
    previous_close: Option<f64>,
    #[serde(rename = "regularMarketDayHigh")]
    regular_market_day_high: Option<f64>,
    #[serde(rename = "regularMarketDayLow")]
    regular_market_day_low: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct YahooIndicators {
    quote: Option<Vec<YahooQuoteSeries>>,
}

#[derive(Debug, Deserialize)]
struct YahooQuoteSeries {
    open: Option<Vec<Option<f64>>>,
    close: Option<Vec<Option<f64>>>,
}

pub fn symbols_key(symbols: &[String]) -> String {
    symbols.join(",")
}

pub fn is_stale(fetched_at: u64, now_unix: u64) -> bool {
    now_unix.saturating_sub(fetched_at) >= 120
}

pub fn load_cache(path: &Path, symbols: &[String]) -> Option<StocksCache> {
    let raw = fs::read_to_string(path).ok()?;
    let cache: StocksCache = serde_json::from_str(&raw).ok()?;
    if cache.symbols_key == symbols_key(symbols) {
        Some(cache)
    } else {
        None
    }
}

pub fn save_cache(path: &Path, cache: &StocksCache) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(cache).map_err(|e| e.to_string())?;
    fs::write(path, json).map_err(|e| e.to_string())
}

pub fn downsample_sparkline(values: &[f64], target_len: usize) -> Vec<f64> {
    if values.is_empty() || target_len == 0 {
        return Vec::new();
    }
    if values.len() <= target_len {
        return values.to_vec();
    }
    if target_len == 1 {
        return vec![values[values.len() - 1]];
    }
    let last_idx = values.len() - 1;
    (0..target_len)
        .map(|i| {
            let idx = (i * last_idx) / (target_len - 1);
            values[idx]
        })
        .collect()
}

pub fn parse_yahoo_chart(raw: &str, fallback_symbol: &str) -> Result<StockQuoteView, String> {
    let parsed: YahooChartResponse =
        serde_json::from_str(raw).map_err(|_| "Couldn't parse stock chart".to_string())?;
    let result = parsed
        .chart
        .result
        .and_then(|mut r| if r.is_empty() { None } else { Some(r.remove(0)) })
        .ok_or_else(|| "Stock symbol not found".to_string())?;

    let meta = result.meta;
    let closes: Vec<f64> = result
        .indicators
        .as_ref()
        .and_then(|ind| ind.quote.as_ref())
        .and_then(|q| q.first())
        .and_then(|q| q.close.as_ref())
        .map(|arr| arr.iter().flatten().copied().filter(|v| v.is_finite()).collect())
        .unwrap_or_default();

    let open = result
        .indicators
        .as_ref()
        .and_then(|ind| ind.quote.as_ref())
        .and_then(|q| q.first())
        .and_then(|q| q.open.as_ref())
        .and_then(|arr| arr.iter().flatten().copied().find(|v| v.is_finite()));

    let price = meta
        .regular_market_price
        .or_else(|| closes.last().copied())
        .ok_or_else(|| "Missing stock price".to_string())?;
    let prev_close = meta
        .chart_previous_close
        .or(meta.previous_close)
        .or(open)
        .unwrap_or(price);

    let change = price - prev_close;
    let change_percent = if prev_close.abs() > f64::EPSILON {
        (change / prev_close) * 100.0
    } else {
        0.0
    };

    Ok(StockQuoteView {
        symbol: meta.symbol.unwrap_or_else(|| fallback_symbol.to_string()),
        name: meta
            .short_name
            .or(meta.long_name)
            .unwrap_or_else(|| fallback_symbol.to_string()),
        exchange: meta.exchange_name.unwrap_or_else(|| "MKT".to_string()),
        price,
        change,
        change_percent,
        open,
        high: meta.regular_market_day_high,
        low: meta.regular_market_day_low,
        currency: meta.currency.unwrap_or_else(|| "USD".to_string()),
        sparkline: downsample_sparkline(&closes, 20),
    })
}

pub async fn fetch_quotes(
    client: &reqwest::Client,
    symbols: &[String],
) -> Result<Vec<StockQuoteView>, String> {
    let mut quotes = Vec::new();
    for symbol in symbols.iter().take(5) {
        let url = format!(
            "https://query1.finance.yahoo.com/v8/finance/chart/{symbol}?interval=5m&range=1d"
        );
        let resp = client
            .get(&url)
            .header("User-Agent", "KuroBar/0.1")
            .send()
            .await;
        if let Ok(resp) = resp {
            if resp.status().is_success() {
                if let Ok(raw) = resp.text().await {
                    if let Ok(quote) = parse_yahoo_chart(&raw, symbol) {
                        quotes.push(quote);
                    }
                }
            }
        }
    }
    if quotes.is_empty() && !symbols.is_empty() {
        return Err("Couldn't load stock quotes".to_string());
    }
    Ok(quotes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_yahoo_chart_and_downsamples_sparkline() {
        let raw = r#"{
            "chart": {
                "result": [{
                    "meta": {
                        "symbol": "NVDA",
                        "shortName": "NVIDIA Corp.",
                        "exchangeName": "NMS",
                        "currency": "USD",
                        "regularMarketPrice": 138.40,
                        "chartPreviousClose": 135.09,
                        "regularMarketDayHigh": 139.10,
                        "regularMarketDayLow": 134.85
                    },
                    "indicators": {
                        "quote": [{
                            "open": [135.20, 136.00],
                            "close": [135.50, null, 136.80, 137.40, 138.40]
                        }]
                    }
                }]
            }
        }"#;

        let quote = parse_yahoo_chart(raw, "NVDA").unwrap();
        assert_eq!(quote.symbol, "NVDA");
        assert_eq!(quote.name, "NVIDIA Corp.");
        assert_eq!(quote.price, 138.40);
        assert!((quote.change - 3.31).abs() < 0.01);
        assert!((quote.change_percent - 2.45).abs() < 0.05);
        assert_eq!(quote.open, Some(135.20));
        assert_eq!(quote.high, Some(139.10));
        assert_eq!(quote.low, Some(134.85));
        assert_eq!(quote.sparkline, vec![135.50, 136.80, 137.40, 138.40]);
    }

    #[test]
    fn downsamples_long_series_preserving_endpoints() {
        let series: Vec<f64> = (0..100).map(|i| i as f64).collect();
        let sampled = downsample_sparkline(&series, 20);
        assert_eq!(sampled.len(), 20);
        assert_eq!(sampled[0], 0.0);
        assert_eq!(sampled[19], 99.0);
    }
}
