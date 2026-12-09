// Behavior port of strategy_reducer at
// https://github.com/googleinterns/power-data-graphing-intern-2020
// Original Python project copyright 2020 Google LLC, Apache-2.0.
use serde_json::{json, Value};

const MAX_INT: u64 = 1 << 53;

fn valid_number(value: &Value) -> bool {
    if let Some(i) = value.as_i64() {
        i.unsigned_abs() <= MAX_INT
    } else if let Some(u) = value.as_u64() {
        u <= MAX_INT
    } else {
        value
            .as_f64()
            .is_some_and(|v| v.is_finite() && v.abs() <= MAX_INT as f64)
    }
}

// Round a ratio of integers once, directly to nearest-even binary64.
// Casting the integer sum first can lose a bit before division.
// The accepted operands fit ±2^53; count is bounded by usize.
fn true_divide(sum: i128, count: usize) -> f64 {
    if sum == 0 {
        return 0.0;
    }
    let n = sum.unsigned_abs();
    let d = count as u128;
    let mut e = d.leading_zeros() as i32 - n.leading_zeros() as i32;
    if if e >= 0 { n < d << e } else { (n << -e) < d } {
        e -= 1;
    }
    // With this input range 52-e >= -1. The scaled numerator is smaller than 2^117.
    let shift = 52 - e;
    let (a, b) = if shift >= 0 {
        (n << shift, d)
    } else {
        (n, d << -shift)
    };
    let (mut q, r) = (a / b, a % b);
    if r * 2 > b || (r * 2 == b && q & 1 == 1) {
        q += 1;
    }
    let value = q as f64 * 2.0_f64.powi(-shift);
    if sum < 0 {
        -value
    } else {
        value
    }
}

pub fn reduce(records: &[Value], strategy: &str, factor: i64) -> Result<Vec<Value>, &'static str> {
    if !matches!(strategy, "min" | "max" | "avg") {
        return Err("invalid strategy; choose min, max or avg");
    }
    for r in records {
        let a = r
            .as_array()
            .ok_or("record must be [timestamp,power,channel]")?;
        if a.len() != 3 || !valid_number(&a[0]) || !valid_number(&a[1]) || !a[2].is_string() {
            return Err(
                "record must be [finite timestamp,finite power,string channel] within ±2^53",
            );
        }
    }
    if factor <= 1 {
        return Ok(records.to_vec());
    }
    let factor = usize::try_from(factor).unwrap_or(usize::MAX);
    let mut results = Vec::new();
    for bucket in records.chunks(factor) {
        if strategy == "avg" {
            fn avg(bucket: &[Value], field: usize) -> f64 {
                // Python sums integer-only buckets exactly before true division.
                if bucket.iter().all(|r| r[field].is_i64()) {
                    let sum: i128 = bucket
                        .iter()
                        .map(|r| i128::from(r[field].as_i64().unwrap()))
                        .sum();
                    true_divide(sum, bucket.len())
                } else {
                    // Preserve addition order for mixed integer/floating point buckets.
                    let mut exact = 0i128;
                    let mut float = None;
                    for r in bucket {
                        let v = &r[field];
                        if let Some(f) = float.as_mut() {
                            *f += v.as_f64().unwrap();
                        } else if let Some(i) = v.as_i64() {
                            exact += i128::from(i);
                        } else {
                            float = Some(exact as f64 + v.as_f64().unwrap());
                        }
                    }
                    float.unwrap_or(exact as f64) / bucket.len() as f64
                }
            }
            let ts = avg(bucket, 0).trunc() as i64;
            // Round the original float, not the float multiplied by 10^4.
            // Fixed decimal formatting avoids changing which side of the tie it is on.
            let power: f64 = format!("{:.4}", avg(bucket, 1))
                .parse()
                .map_err(|_| "invalid average")?;
            results.push(json!([ts, power, bucket[0][2]]));
        } else {
            let mut best = &bucket[0];
            for r in &bucket[1..] {
                let (p, q) = (r[1].as_f64().unwrap(), best[1].as_f64().unwrap());
                if (strategy == "max" && p > q) || (strategy == "min" && p < q) {
                    best = r;
                }
            }
            results.push(best.clone());
        }
    }
    Ok(results)
}
