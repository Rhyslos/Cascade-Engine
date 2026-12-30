// Light, and the colours a screen shows it as.

// A colour as it's written, as light.
fn light_of(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3(2.4)), c / 12.92, c <= vec3(0.04045));
}

// Light as a colour the screen shows: bright light softly held back, so
// nothing's burnt out.
fn shown(light: vec3<f32>) -> vec3<f32> {
    let c = light * 1.12 / 0.6;
    let a = vec3(
        dot(vec3(0.59719, 0.35458, 0.04823), c),
        dot(vec3(0.07600, 0.90834, 0.01566), c),
        dot(vec3(0.02840, 0.13383, 0.83777), c),
    );
    let b = (a * (a + 0.0245786) - 0.000090537) / (a * (0.983729 * a + 0.4329510) + 0.238081);
    let d = clamp(vec3(
        dot(vec3(1.60475, -0.53108, -0.07367), b),
        dot(vec3(-0.10208, 1.10813, -0.00605), b),
        dot(vec3(-0.00327, -0.07276, 1.07602), b),
    ), vec3(0.0), vec3(1.0));
    return select(1.055 * pow(d, vec3(1.0 / 2.4)) - 0.055, d * 12.92, d <= vec3(0.0031308));
}

// The light that's shown as `c`: the other way round. What's burnt out was at least
// that bright.
fn unshown(c: vec3<f32>) -> vec3<f32> {
    let d = light_of(c);
    let b = min(vec3(
        dot(vec3(0.6430380, 0.3111868, 0.0457755), d),
        dot(vec3(0.0592687, 0.9314364, 0.0092949), d),
        dot(vec3(0.0059619, 0.0639290, 0.9301184), d),
    ), vec3(0.985));
    // How `shown` holds light back, solved for the light.
    let k = 1.0 - 0.983729 * b;
    let l = 0.0245786 - 0.4329510 * b;
    let a = (-l + sqrt(l * l + 4.0 * k * (0.000090537 + 0.238081 * b))) / (2.0 * k);
    return max(vec3(
        dot(vec3(1.7647410, -0.6757780, -0.0889630), a),
        dot(vec3(-0.1470280, 1.1602520, -0.0132240), a),
        dot(vec3(-0.0363370, -0.1624360, 1.1987730), a),
    ), vec3(0.0)) * 0.6 / 1.12;
}
