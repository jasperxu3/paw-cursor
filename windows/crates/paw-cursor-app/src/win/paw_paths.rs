//! Scheme-3 tray paw silhouette + 3 toe-slit paths from ui-redesign-v1 §2.1
//! (same coordinates as art/orange/arrow.svg, 32×32 grid).

pub type Pt = (f32, f32);

const SILHOUETTE: &str = "M 7.55 18.85 C 4.50 18.10, 2.15 15.90, 2.25 13.30 C 2.35 10.60, 4.00 9.50, 5.05 9.30 C 4.75 6.80, 6.50 4.00, 9.35 3.90 C 10.45 3.88, 11.15 4.00, 11.65 4.20 C 12.60 2.30, 14.35 1.65, 15.95 1.70 C 17.95 1.75, 19.45 3.05, 19.95 4.70 C 21.85 4.55, 24.55 5.65, 25.30 8.40 C 25.70 9.95, 25.35 11.40, 25.20 12.35 C 25.15 14.25, 27.00 16.75, 28.70 19.25 C 30.55 21.95, 30.65 24.95, 28.45 27.35 C 25.95 30.05, 20.55 30.55, 16.50 29.05 C 13.15 27.80, 10.15 24.10, 7.95 19.65 C 7.75 19.25, 7.65 19.00, 7.55 18.85 Z";
const TOE1: &str = "M 4.6 9.2 C 6.6 9.5, 8.2 10.4, 9.5 11.9";
const TOE2: &str = "M 11.4 3.8 C 13.1 4.8, 14.4 6.5, 15.3 8.9";
const TOE3: &str = "M 19.9 4.3 C 20.3 5.5, 20.5 6.9, 20.4 8.4";

#[derive(Clone, Copy)]
enum Seg {
    Move(f32, f32),
    Line(f32, f32),
    Cubic(f32, f32, f32, f32, f32, f32),
}

fn parse(d: &str) -> Vec<Seg> {
    let mut tokens: Vec<String> = Vec::new();
    let mut cur = String::new();
    for ch in d.chars() {
        if ch.is_ascii_alphabetic() {
            if !cur.is_empty() {
                tokens.push(std::mem::take(&mut cur));
            }
            tokens.push(ch.to_string());
        } else if ch.is_whitespace() || ch == ',' {
            if !cur.is_empty() {
                tokens.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }
    let mut segs = Vec::new();
    let mut i = 0;
    let mut cmd = 'M';
    while i < tokens.len() {
        let tok = &tokens[i];
        if tok.len() == 1 && tok.as_bytes()[0].is_ascii_alphabetic() {
            cmd = tok.as_bytes()[0] as char;
            i += 1;
            continue;
        }
        let num = |idx: &mut usize| -> f32 {
            let v = tokens[*idx].parse::<f32>().unwrap_or(0.0);
            *idx += 1;
            v
        };
        match cmd {
            'M' | 'L' => {
                let x = num(&mut i);
                let y = num(&mut i);
                if cmd == 'M' {
                    segs.push(Seg::Move(x, y));
                    cmd = 'L';
                } else {
                    segs.push(Seg::Line(x, y));
                }
            }
            'C' => {
                let x1 = num(&mut i);
                let y1 = num(&mut i);
                let x2 = num(&mut i);
                let y2 = num(&mut i);
                let x = num(&mut i);
                let y = num(&mut i);
                segs.push(Seg::Cubic(x1, y1, x2, y2, x, y));
            }
            _ => {
                i += 1;
            }
        }
    }
    segs
}

fn flatten(d: &str) -> Vec<Pt> {
    let mut pts = Vec::new();
    let mut cursor = (0.0f32, 0.0f32);
    for seg in parse(d) {
        match seg {
            Seg::Move(x, y) => {
                cursor = (x, y);
                pts.push(cursor);
            }
            Seg::Line(x, y) => {
                cursor = (x, y);
                pts.push(cursor);
            }
            Seg::Cubic(x1, y1, x2, y2, x3, y3) => {
                let (x0, y0) = cursor;
                for step in 1..=10 {
                    let t = step as f32 / 10.0;
                    let u = 1.0 - t;
                    let x = u * u * u * x0
                        + 3.0 * u * u * t * x1
                        + 3.0 * u * t * t * x2
                        + t * t * t * x3;
                    let y = u * u * u * y0
                        + 3.0 * u * u * t * y1
                        + 3.0 * u * t * t * y2
                        + t * t * t * y3;
                    pts.push((x, y));
                }
                cursor = (x3, y3);
            }
        }
    }
    pts
}

pub fn silhouette() -> Vec<Pt> {
    flatten(SILHOUETTE)
}

pub fn toes() -> [Vec<Pt>; 3] {
    [flatten(TOE1), flatten(TOE2), flatten(TOE3)]
}

/// Map 32-grid coordinates into a pixel icon canvas, centered on the silhouette bbox.
pub struct Mapping {
    pub k: f32,
    pub cx: f32,
    pub cy: f32,
}

impl Mapping {
    pub fn for_size(size: f32) -> Self {
        // bbox center ≈ (16.45, 16.10), extents ≈ 28.9
        let k = (size * 0.92) / 28.9;
        Self {
            k,
            cx: size / 2.0,
            cy: size / 2.0,
        }
    }

    pub fn pt(&self, p: &Pt) -> (f32, f32) {
        (
            (p.0 - 16.45) * self.k + self.cx,
            (p.1 - 16.10) * self.k + self.cy,
        )
    }
}
