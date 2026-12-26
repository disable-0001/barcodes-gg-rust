# Rust client for barcode lookup, sneaker prices and eBay sold prices

A small crate for the [Barcodes.gg](https://barcodes.gg) API.

- **Barcode lookup:** from a UPC, EAN or GTIN to the sneaker or streetwear item, its style code and its size.
- **Resale prices per size:** StockX, Alias (GOAT), eBay and ten other marketplaces.
- **eBay sold prices:** what any product sold for on 16 eBay sites, with the median, the units sold and the sell-through.
- **Offline functions:** check digit, GTIN validation and GTIN-14 as a database key. They need no account and send no request.

We run the API, and this crate is ours. The methods block, and they return `serde_json::Value`.

```sh
cargo add barcodes-gg
```

## Validate a UPC, EAN or GTIN (offline)

```rust
use barcodes_gg::gtin;

assert!(gtin::is_valid("194182854817"));
assert_eq!(gtin::check_digit("400638133393"), Some(1));
assert_eq!(gtin::to_gtin14("194182854817").as_deref(), Some("00194182854817"));
```

Keep a barcode as text, never as a number. A number loses the zeros at the front of a UPC.

## Look up a barcode

Make an account on [barcodes.gg](https://barcodes.gg/pricing) and create an API token. A new account has 250 test calls for 7 days, without a payment method.

```rust,no_run
use barcodes_gg::Client;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::new(std::env::var("BARCODES_TOKEN")?);

    match client.barcode("030888324103")? {
        // Nike Dunk Low Retro White Black Panda DD1391-100 US 7
        Some(item) => println!(
            "{} {} US {}",
            item["product"]["product_name"].as_str().unwrap_or(""),
            item["product"]["product_style_code"].as_str().unwrap_or(""),
            item["barcode"]["product_size"]["us"].as_str().unwrap_or("")
        ),
        // Such an answer costs no call.
        None => println!("The API has no product for this barcode."),
    }

    // Prices per size
    if let Some(prices) = client.prices("DD1391-100", &[("sites", "stockx,alias"), ("currency", "EUR")])? {
        for site in prices["sites"].as_array().into_iter().flatten() {
            for size in site["sizes"].as_array().into_iter().flatten() {
                // Alias uses the key "ask"
                let ask = if size["price"].is_null() { &size["ask"] } else { &size["price"] };
                println!("{} US {}: {} {}", site["site"], size["us"], ask, site["currency"]);
            }
        }
    }

    // What a product sold for on eBay Germany in the last 30 days
    if let Some(sold) = client.sold(&[("q", "lego 75192"), ("site", "de"), ("condition", "new"), ("days", "30")])? {
        println!("median {} {}, {} units sold", sold["summary"]["median"], sold["summary"]["currency"], sold["summary"]["units_sold"]);
    }
    Ok(())
}
```

`client.prices_by_barcode(code, &[])` returns only the size that the barcode names. This is useful after a scan of a shoe box.
The eBay search works for every product, not only for sneakers, and you need no eBay developer account. The parameters are in the [documentation of the sold search](https://barcodes.gg/guide/docs/api-instructions/sold-search/).

`client.get(&["v2", "prices", "history", "DD1391-100"], &[("days", "90")])` calls each GET endpoint of the [OpenAPI file](https://barcodes.gg/openapi.json).

## Errors

A method returns `Ok(None)` or an empty list when the API has no result. For every other problem it returns `barcodes_gg::Error` with the HTTP `status`:

| Status | Meaning |
|---|---|
| 401, 403 | The token is wrong, or it does not have the ability for this endpoint |
| 422 | A parameter is not valid |
| 429 | Too many requests. Wait for `retry_after` seconds |
| 503 | The source did not answer. Try again later |
| 0 | No answer came, for example after a timeout |

## Test

```sh
cargo test                                      # offline
BARCODES_TOKEN=... cargo test -- --ignored      # calls the API (4 calls)
```

## Other languages

[Python](https://github.com/disable-0001/barcodes-gg-python), [Ruby](https://github.com/disable-0001/barcodes-gg-ruby), [Go](https://github.com/disable-0001/barcodes-gg-go), [PHP](https://github.com/disable-0001/barcodes-gg-php), [Dart and Flutter](https://github.com/disable-0001/barcodes-gg-dart), [TypeScript](https://github.com/Murked/barcodes-js-sdk), [MCP server for Claude, ChatGPT and Cursor](https://github.com/disable-0001/barcodes-gg-mcp).

MIT license. The marketplace names belong to their owners. Barcodes.gg is not connected to them.
