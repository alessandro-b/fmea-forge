//! N-version alternate A: log-domain transliteration of the SPEC-CALC
//! formulas. Every product chain is computed as a sum of logarithms and
//! exponentiated once at the end — a numerically different route from the
//! primary's direct products. Written against SPEC-CALC §4/§5/§6.13 text.

/// TCY_SOLDER (SPEC-CALC §5): computed as exp(Σ ln(term)).
pub fn tcy_solder_log(n: f64, t_annual: f64, theta: f64, dt: f64, tmax: f64) -> f64 {
    let ln_freq = (12.0 * n).ln() - t_annual.ln();
    let ln_duration = (1.0 / 3.0) * (theta.min(2.0).ln() - 2.0f64.ln());
    let ln_amplitude = 1.9 * (dt.ln() - 20.0f64.ln());
    let arrhenius_exponent = 1414.0 * (1.0 / 313.0 - 1.0 / (tmax + 273.0));
    (ln_freq + ln_duration + ln_amplitude + arrhenius_exponent).exp()
}

/// Π_application (SPEC-CALC §4) + Π_induced exponent, all in log domain.
pub fn pi_induced_log(placement: f64, grades: &[u8], rugg: f64, cs: f64) -> f64 {
    const WEIGHTS: [f64; 8] = [20.0, 10.0, 4.0, 15.0, 4.0, 8.0, 3.0, 2.0];
    let mut acc = 0.0;
    for (g, w) in grades.iter().zip(WEIGHTS.iter()) {
        let mark = match g {
            0 => 1.0,
            1 => 3.2,
            _ => 10.0,
        };
        acc += mark * w;
    }
    let app = acc / 66.0;
    // (place·app·rugg)^(0.511·ln cs) = exp(0.511·ln(cs)·(ln place + ln app + ln rugg))
    (0.511 * cs.ln() * (placement.ln() + app.ln() + rugg.ln())).exp()
}

/// Relay operating thermal chain (SPEC-CALC §6.13), log-domain.
pub fn relay_thermal_log(
    t_eff: f64,
    chem: f64,
    man_per_hour: f64,
    gold: bool,
    below_2a: bool,
    pole_dt: u32,
    pole_st: u32,
) -> f64 {
    // T′ per docs/discrepancies/004 (the reference implementation reading).
    let t_prime = if t_eff <= 0.0 {
        40.0 - t_eff
    } else if t_eff <= 40.0 {
        40.0
    } else {
        t_eff
    };
    let pi_me_contact: f64 = if gold { 1.5 } else { 1.0 };
    let pi_th_breaking: f64 = if below_2a { 1.8 } else { 1.2 };
    let pi_pole = 1.25 * f64::from(pole_dt) + 0.5 * f64::from(pole_st) + 0.5;
    let pi_man = if man_per_hour <= 1.0 {
        1.0
    } else {
        man_per_hour.sqrt()
    };
    let pi_th_contact = if t_eff <= 125.0 {
        1.0
    } else {
        pi_me_contact * pi_pole
    };
    let exponent = 2901.0 * (1.0 / 313.0 - 1.0 / (273.0 + t_prime)); // 11604·0.25 = 2901
    (0.29f64.ln()
        + (1.0 + chem).ln()
        + pi_man.ln()
        + pi_th_contact.ln()
        + pi_th_breaking.ln()
        + exponent)
        .exp()
}
