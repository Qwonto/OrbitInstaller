// Orthographic swept chrome knot, evaluated only during the build.
// No external texture, font, WebView or GPU is needed.
use std::f32::consts::TAU;

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t.clamp(0., 1.))
}
fn studio(v: f32) -> [f32; 3] {
    const STOPS: &[(f32, [f32; 3])] = &[
        (-1.0, [14., 18., 30.]),
        (-0.88, [53., 70., 113.]),
        (-0.77, [176., 205., 241.]),
        (-0.68, [235., 245., 255.]),
        (-0.64, [99., 120., 160.]),
        (-0.55, [44., 48., 66.]),
        (-0.44, [5., 8., 18.]),
        (-0.38, [11., 19., 42.]),
        (-0.28, [114., 126., 153.]),
        (-0.25, [242., 247., 255.]),
        (-0.21, [255., 255., 255.]),
        (-0.19, [171., 197., 231.]),
        (-0.15, [42., 58., 98.]),
        (-0.09, [15., 22., 42.]),
        (0.0, [10., 14., 28.]),
        (0.03, [40., 50., 74.]),
        (0.08, [183., 203., 238.]),
        (0.13, [255., 255., 255.]),
        (0.2, [218., 228., 243.]),
        (0.39, [95., 108., 136.]),
        (0.48, [50., 60., 85.]),
        (0.57, [28., 27., 45.]),
        (0.66, [106., 110., 137.]),
        (0.76, [247., 243., 247.]),
        (0.82, [229., 235., 248.]),
        (1., [119., 143., 185.]),
    ];
    for s in STOPS.windows(2) {
        if v <= s[1].0 {
            return mix(s[0].1, s[1].1, (v - s[0].0) / (s[1].0 - s[0].0));
        }
    }
    STOPS.last().unwrap().1
}
pub fn knot(n: usize) -> Vec<u8> {
    let s = n * 2;
    let k = s as f32 / 320.;
    let mut normals = vec![[0.0f32, 0., 0., -1000.]; s * s];
    for i in 0..(s * 5) {
        let t = i as f32 / (s * 5) as f32 * TAU;
        let r = 86. + 33. * (3. * t).cos();
        let x = r * (2. * t).cos();
        let y = r * (2. * t).sin();
        let z = 42. * (3. * t).sin();
        let (sn, cs) = (0.44f32).sin_cos();
        let (y, z) = (y * cs - z * sn, z * cs + y * sn);
        let (sn, cs) = (0.38f32).sin_cos();
        let (x, z) = (x * cs + z * sn, z * cs - x * sn);
        let (sn, cs) = (-0.30f32).sin_cos();
        let (x, y) = ((170. + x * cs - y * sn) * k, (153. + y * cs + x * sn) * k);
        let thick = (19. + 3.5 * (3. * t - 0.8).cos()) * k;
        for yy in (y - thick).max(0.) as usize..((y + thick + 1.) as usize).min(s) {
            let ny = (yy as f32 + 0.5 - y) / thick;
            for xx in (x - thick).max(0.) as usize..((x + thick + 1.) as usize).min(s) {
                let nx = (xx as f32 + 0.5 - x) / thick;
                let nz2 = 1. - nx * nx - ny * ny;
                if nz2 <= 0. {
                    continue;
                }
                let nz = nz2.sqrt();
                let depth = z * k + thick * nz;
                let p = &mut normals[yy * s + xx];
                if depth > p[3] {
                    *p = [nx, ny, nz, depth];
                }
            }
        }
    }
    let mut pixels = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let mut sum = [0.; 3];
            let mut a = 0;
            for oy in 0..2 {
                for ox in 0..2 {
                    let [nx, ny, nz, depth] = normals[(2 * y + oy) * s + 2 * x + ox];
                    if depth < -999. {
                        continue;
                    }
                    let rx = 2. * nx * nz;
                    let ry = 2. * ny * nz;
                    let rz = 2. * nz * nz - 1.;
                    let mut c =
                        studio(0.93 * ry + 0.26 * rx - 0.09 * rz + 0.13 * (2. * rx + rz).sin());
                    let side = ((rx + 0.65) / 0.15).powi(2);
                    c = mix(c, [116., 203., 255.], 0.47 * (-side).exp());
                    c = mix(c, [90., 155., 255.], 0.74 * (1. - nz).powi(5));
                    let light = (0.80 + 0.27 * depth / k / 80.).clamp(0.39, 1.08);
                    for j in 0..3 {
                        sum[j] += c[j] * light;
                    }
                    a += 1;
                }
            }
            let idx = (y * n + x) * 4;
            if a != 0 {
                for j in 0..3 {
                    pixels[idx + j] = (sum[j] / a as f32).round() as u8;
                }
            }
            pixels[idx + 3] = (a * 255 / 4) as u8;
        }
    }
    pixels
}
fn dib(n: usize) -> Vec<u8> {
    let p = knot(n);
    let mut b = Vec::new();
    let mask = n.div_ceil(32) * 4 * n;
    for v in [
        40,
        n as u32,
        2 * n as u32,
        0x00200001,
        0,
        (4 * n * n + mask) as u32,
        0,
        0,
        0,
        0,
    ] {
        b.extend(v.to_le_bytes());
    }
    for y in (0..n).rev() {
        for x in 0..n {
            let i = (x + y * n) * 4;
            b.extend([p[i + 2], p[i + 1], p[i], p[i + 3]]);
        }
    }
    b.resize(b.len() + mask, 0);
    b
}
pub fn ico() -> Vec<u8> {
    let ns = [16, 24, 32, 48, 64, 128, 256];
    let mut b = vec![0, 0, 1, 0, ns.len() as u8, 0];
    let mut data = Vec::new();
    for &n in &ns {
        let image = dib(n);
        b.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        b.extend((image.len() as u32).to_le_bytes());
        b.extend(((6 + 16 * ns.len() + data.len()) as u32).to_le_bytes());
        data.extend(image);
    }
    b.extend(data);
    b
}
