#![doc = include_str!("../README.md")]

use serde_json::Value;
use std::time::Duration;

/// The API answered with an error, or no answer came.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    /// HTTP status, or 0 when no usable answer came.
    pub status: u16,
    /// Seconds to wait after a 429 or 503.
    pub retry_after: Option<u64>,
    /// The text of the API or of the network error.
    pub message: String,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} (status {})", self.message, self.status)
    }
}

impl std::error::Error for Error {}

/// Client for the Barcodes.gg API. The methods block and return the decoded JSON.
pub struct Client {
    agent: ureq::Agent,
    token: String,
    base_url: String,
}

impl Client {
    /// `token` is an API token from <https://barcodes.gg>.
    pub fn new(token: impl Into<String>) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(60))
            .user_agent(concat!("barcodes-gg-rust/", env!("CARGO_PKG_VERSION")))
            .build();
        Self { agent, token: token.into(), base_url: "https://barcodes.gg/api".into() }
    }

    /// The product and the size of a UPC, EAN or GTIN: the keys `product` and `barcode`.
    /// `None` when the API has no product for it. Such an answer costs no call.
    pub fn barcode(&self, code: &str) -> Result<Option<Value>, Error> {
        self.get(&["v2", "barcode", "lookup", code], &[("fields", "*")])
    }

    /// The products of a style code (SKU) such as `DD1391-100`.
    pub fn style_code(&self, style_code: &str) -> Result<Vec<Value>, Error> {
        let answer = self.get(&["v2", "product", "lookup", "sku", style_code], &[])?;
        Ok(match results(answer) {
            Some(Value::Array(products)) => products,
            _ => Vec::new(),
        })
    }

    /// Resale prices of all sizes of a style code, or `None` when there are none.
    /// For example `&[("sites", "stockx,alias"), ("currency", "EUR")]`.
    pub fn prices(&self, style_code: &str, query: &[(&str, &str)]) -> Result<Option<Value>, Error> {
        Ok(results(self.get(&["v2", "prices", style_code], query)?))
    }

    /// Resale prices of the one size that a barcode names, or `None` when there are none.
    pub fn prices_by_barcode(&self, code: &str, query: &[(&str, &str)]) -> Result<Option<Value>, Error> {
        Ok(results(self.get(&["v2", "prices", "barcode", code], query)?))
    }

    /// Sold listings of eBay: the keys `summary` and `results`. Send `q`, `barcode` or `style_code`.
    pub fn sold(&self, query: &[(&str, &str)]) -> Result<Option<Value>, Error> {
        self.get(&["v2", "prices", "sold"], query)
    }

    /// Any GET endpoint of <https://barcodes.gg/openapi.json>, as path segments.
    /// `None` when the API has no result.
    pub fn get(&self, path: &[&str], query: &[(&str, &str)]) -> Result<Option<Value>, Error> {
        let mut url = self.base_url.clone();
        for segment in path {
            url.push('/');
            url.push_str(&escape(segment));
        }
        let mut request = self.agent.get(&url).set("Authorization", &format!("Bearer {}", self.token)).set("Accept", "application/json");
        for (key, value) in query {
            request = request.query(key, value);
        }
        let response = match request.call() {
            Ok(response) | Err(ureq::Error::Status(_, response)) => response,
            Err(e) => return Err(Error { status: 0, retry_after: None, message: e.to_string() }),
        };
        let status = response.status();
        let retry_after = response.header("retry-after").and_then(|v| v.parse().ok());
        let data: Value = response.into_json().unwrap_or(Value::Null);
        if status != 200 || !data.is_object() {
            let message = data["message"].as_str().map_or_else(|| format!("HTTP {status}"), str::to_owned);
            return Err(Error { status, retry_after, message });
        }
        Ok(if data["error"].as_bool() == Some(true) { None } else { Some(data) })
    }
}

fn results(answer: Option<Value>) -> Option<Value> {
    answer.and_then(|mut data| match data["results"].take() {
        Value::Null => None,
        found => Some(found),
    })
}

fn escape(segment: &str) -> String {
    segment
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Offline functions for UPC, EAN and GTIN codes. They need no account and send no request.
pub mod gtin {
    /// The check digit for a code without its last digit, or `None` when the text is not a row of digits.
    pub fn check_digit(digits: &str) -> Option<u8> {
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let sum: usize = digits.bytes().rev().enumerate().map(|(i, b)| usize::from(b - b'0') * if i % 2 == 0 { 3 } else { 1 }).sum();
        Some(((10 - sum % 10) % 10) as u8)
    }

    /// True for 8, 12, 13 or 14 digits with a correct check digit. It does not prove that a product exists.
    pub fn is_valid(code: &str) -> bool {
        matches!(code.len(), 8 | 12..=14)
            && code.is_ascii()
            && check_digit(&code[..code.len() - 1]).is_some_and(|d| code.as_bytes()[code.len() - 1] == b'0' + d)
    }

    /// A valid code with zeros in front until it has 14 digits, or `None`. A UPC with 12 digits and the
    /// same code as an EAN with 13 digits give one result, so it is a good database key.
    pub fn to_gtin14(code: &str) -> Option<String> {
        is_valid(code).then(|| format!("{code:0>14}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline() {
        assert_eq!(gtin::check_digit("400638133393"), Some(1));
        assert_eq!(gtin::check_digit("12x"), None);
        assert_eq!(gtin::check_digit(""), None);
        assert!(gtin::is_valid("194182854817"));
        for bad in ["194182854818", "194182854817\n", "12345", "", "éééééé"] {
            assert!(!gtin::is_valid(bad), "{bad:?}");
        }
        assert_eq!(gtin::to_gtin14("194182854817").as_deref(), Some("00194182854817"));
        assert_eq!(gtin::to_gtin14("0194182854817").as_deref(), Some("00194182854817"));
        assert_eq!(escape("a/b c"), "a%2Fb%20c");
    }

    /// `BARCODES_TOKEN=... cargo test -- --ignored` (4 calls)
    #[test]
    #[ignore]
    fn live() {
        let client = Client::new(std::env::var("BARCODES_TOKEN").unwrap());
        let item = client.barcode("030888324103").unwrap().unwrap();
        assert_eq!(item["product"]["product_style_code"], "DD1391-100");
        assert_eq!(item["barcode"]["product_size"]["us"], "7");
        assert_eq!(client.barcode("000000000000").unwrap(), None);
        assert!(!client.style_code("DD1391-100").unwrap().is_empty());
        let prices = client.prices_by_barcode("030888324103", &[("fresh", "cache")]).unwrap().unwrap();
        assert!(!prices["sites"].as_array().unwrap().is_empty());
        let sold = client.sold(&[("q", "lego 75192"), ("condition", "new"), ("count", "10")]).unwrap().unwrap();
        assert!(sold["summary"]["median"].as_f64().unwrap() > 0.0);
        assert_eq!(Client::new("wrong").barcode("030888324103").unwrap_err().status, 401);
    }
}
