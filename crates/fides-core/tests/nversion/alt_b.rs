//! N-version alternate B: stepwise tabulated evaluation. Each chain is
//! computed as an explicit sequence of named intermediate values pushed
//! through a small table, mirroring how the calculation would be filled in
//! by hand next to the Guide. Written against SPEC-CALC §4/§5/§6.13 text.

/// TCY_SOLDER (SPEC-CALC §5), four tabulated steps multiplied at the end.
pub fn tcy_solder_steps(n: f64, t_annual: f64, theta: f64, dt: f64, tmax: f64) -> f64 {
    let mut table: Vec<f64> = Vec::new();
    // Step 1: monthly-equivalent cycle frequency 12·N/t.
    table.push(12.0 * n / t_annual);
    // Step 2: cycle-duration factor (min(θ,2)/2)^(1/3).
    let capped = if theta < 2.0 { theta } else { 2.0 };
    table.push((capped / 2.0).cbrt());
    // Step 3: amplitude factor (ΔT/20)^1.9.
    table.push((dt / 20.0).powf(1.9));
    // Step 4: Arrhenius factor at 0.122 eV around 40 °C.
    table.push((1414.0 * (1.0 / 313.0 - 1.0 / (tmax + 273.0))).exp());
    table.iter().product()
}

/// Π_induced (SPEC-CALC §4), grades accumulated row by row like the Guide's
/// worksheet, then the sensitivity exponent applied via powf.
pub fn pi_induced_steps(placement: f64, grades: &[u8], rugg: f64, cs: f64) -> f64 {
    let weights = [20.0, 10.0, 4.0, 15.0, 4.0, 8.0, 3.0, 2.0];
    let marks = [1.0, 3.2, 10.0];
    let mut worksheet_total = 0.0;
    for (i, &g) in grades.iter().enumerate() {
        worksheet_total += weights[i] * marks[usize::from(g)];
    }
    let pi_application = worksheet_total / 66.0;
    let base = placement * pi_application * rugg;
    base.powf(0.511 * cs.ln())
}

/// Relay operating thermal chain (SPEC-CALC §6.13), tabulated.
pub fn relay_thermal_steps(
    t_eff: f64,
    chem: f64,
    man_per_hour: f64,
    gold: bool,
    below_2a: bool,
    pole_dt: u32,
    pole_st: u32,
) -> f64 {
    // Row 1: T′ lookup (three-branch table; cold branch per discrepancy 004).
    let t_prime = match t_eff {
        t if t <= 0.0 => 40.0 - t,
        t if t <= 40.0 => 40.0,
        t => t,
    };
    // Row 2: contact/pole aggravation above 125 °C.
    let pole = 1.25 * f64::from(pole_dt) + 0.5 * f64::from(pole_st) + 0.5;
    let contact = if t_eff > 125.0 {
        (if gold { 1.5 } else { 1.0 }) * pole
    } else {
        1.0
    };
    // Row 3: breaking capacity.
    let breaking = if below_2a { 1.8 } else { 1.2 };
    // Row 4: manoeuvres.
    let man = if man_per_hour > 1.0 {
        man_per_hour.sqrt()
    } else {
        1.0
    };
    // Row 5: exponential at Ea·coefficient 0.25.
    let expo = (11604.0 * 0.25 * (1.0 / 313.0 - 1.0 / (273.0 + t_prime))).exp();
    // Final product in worksheet order.
    0.29 * (1.0 + chem) * man * contact * breaking * expo
}
