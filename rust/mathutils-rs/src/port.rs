//! The Rust port of `MeloongCore/Shared/Utils/MathUtils.cs`.

#![forbid(unsafe_code)]

fn err_overflow() -> String {
    "System.OverflowException: Negating the minimum value of a twos complement number is invalid."
        .to_string()
}

/// .NET `Math.Round(Double, Int32)`（.NET 10 / v10.0.0 实现，四舍六入五成双）。
fn math_round_digits(value: f64, digits: i64) -> Result<f64, String> {
    if !(0..=15).contains(&digits) {
        return Err(
            "System.ArgumentOutOfRangeException: Rounding digits must be between 0 and 15, inclusive. (Parameter 'digits')"
                .to_string(),
        );
    }
    if value.abs() < 1e16 {
        const POW10: [f64; 16] = [
            1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15,
        ];
        let power10 = POW10[digits as usize];
        return Ok((value * power10).round_ties_even() / power10);
    }
    Ok(value)
}

/// Port of `Lerp` (`MeloongCore/Shared/Utils/MathUtils.cs:92`).
pub fn lerp(start: f64, end: f64, percentage: f64) -> Result<f64, String> {
    math_round_digits(start + (end - start) * percentage, 7)
}

/// Port of `Bezier` (`MeloongCore/Shared/Utils/MathUtils.cs:98`).
///
/// `accuracy` defaults to `0.01` in the source.
pub fn bezier(t: f64, x1: f64, y1: f64, x2: f64, y2: f64, accuracy: f64) -> Result<f64, String> {
    if t < 0.0000001 || t.is_nan() {
        return Ok(0.0);
    }
    if t > 0.9999999 {
        return Ok(1.0);
    }
    let mut a = t;
    let mut b;
    let mut max_iterations: i32 = 1000;
    loop {
        b = 3.0 * a * ((0.33333333 + x1 - x2) * a * a + (x2 - 2.0 * x1) * a + x1);
        a += (t - b) * 0.5;
        max_iterations -= 1;
        if (b - t).abs() < accuracy || max_iterations <= 0 {
            break;
        }
    }
    Ok(3.0 * a * ((0.33333333 + y1 - y2) * a * a + (y2 - 2.0 * y1) * a + y1))
}

/// Port of `IsNear` (`MeloongCore/Shared/Utils/MathUtils.cs:116`).
///
/// `tolerance` defaults to `1e-6` in the source.
pub fn is_near(value: f64, target: f64, tolerance: f64) -> Result<bool, String> {
    Ok((value - target).abs() < tolerance)
}

/// Port of `GetPrimeFactors` (`MeloongCore/Shared/Utils/MathUtils.cs:122`).
pub fn get_prime_factors(num: i64) -> Result<Vec<i64>, String> {
    let n = i32::try_from(num).map_err(|_| err_overflow())?;
    // Math.Abs(Integer.MinValue) 在 VB/C# 中溢出
    let mut num = if n == i32::MIN {
        return Err(err_overflow());
    } else {
        n.abs()
    };
    let mut out = Vec::new();
    while num % 2 == 0 && num > 1 {
        out.push(2);
        num /= 2;
    }
    let mut i: i32 = 3;
    let mut max_factor = (num as f64).sqrt() as i32;
    while i <= max_factor {
        while num % i == 0 {
            out.push(i as i64);
            num /= i;
            max_factor = (num as f64).sqrt() as i32;
        }
        i += 2;
    }
    if num > 2 {
        out.push(num as i64);
    }
    Ok(out)
}
