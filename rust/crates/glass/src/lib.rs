//! PCLFE-Next「液态玻璃」渲染核心（纯 Rust，无第三方依赖）。
//!
//! 只做像素运算，GUI 框架无关：
//! - [`backdrop`]：生成液态玻璃风格的彩色背景（柔和光斑 + 渐变）；
//! - [`blur`]：可分离盒式模糊（三次迭代近似高斯）；
//! - [`refract`]：折射/液态扭曲（正弦位移场 + 轻微色散），模拟玻璃厚度造成的画面弯曲。

/// RGBA8 图像缓冲（行优先，每像素 4 字节）。
#[derive(Clone)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u8>,
}

impl Image {
    pub fn new(width: usize, height: usize) -> Self {
        let width = width.max(1);
        let height = height.max(1);
        Self {
            width,
            height,
            data: vec![0; width * height * 4],
        }
    }

    #[inline]
    fn idx(&self, x: usize, y: usize) -> usize {
        (y * self.width + x) * 4
    }

    #[inline]
    fn clamp_xy(&self, x: i32, y: i32) -> (usize, usize) {
        let x = x.clamp(0, self.width as i32 - 1) as usize;
        let y = y.clamp(0, self.height as i32 - 1) as usize;
        (x, y)
    }

    /// 双线性采样（坐标为像素单位，像素中心在 +0.5 处）。
    pub fn sample_bilinear(&self, fx: f32, fy: f32) -> [f32; 4] {
        let x0 = fx.floor();
        let y0 = fy.floor();
        let tx = fx - x0;
        let ty = fy - y0;
        let x0 = x0 as i32;
        let y0 = y0 as i32;
        let (x0c, y0c) = self.clamp_xy(x0, y0);
        let (x1c, y1c) = self.clamp_xy(x0 + 1, y0);
        let (x2c, y2c) = self.clamp_xy(x0, y0 + 1);
        let (x3c, y3c) = self.clamp_xy(x0 + 1, y0 + 1);
        let p00 = &self.data[self.idx(x0c, y0c)..self.idx(x0c, y0c) + 4];
        let p10 = &self.data[self.idx(x1c, y1c)..self.idx(x1c, y1c) + 4];
        let p01 = &self.data[self.idx(x2c, y2c)..self.idx(x2c, y2c) + 4];
        let p11 = &self.data[self.idx(x3c, y3c)..self.idx(x3c, y3c) + 4];
        let mut out = [0f32; 4];
        for c in 0..4 {
            let top = p00[c] as f32 * (1.0 - tx) + p10[c] as f32 * tx;
            let bottom = p01[c] as f32 * (1.0 - tx) + p11[c] as f32 * tx;
            out[c] = top * (1.0 - ty) + bottom * ty;
        }
        out
    }
}

/// HSL → RGB（h: 0..360，s/l: 0..1）。
fn hsl_to_rgb(h: f32, s: f32, l: f32) -> [f32; 3] {
    let h = ((h % 360.0) + 360.0) % 360.0 / 360.0;
    if s <= 0.0 {
        return [l, l, l];
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let f = |t: f32| -> f32 {
        let t = ((t % 1.0) + 1.0) % 1.0;
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    [f(h + 1.0 / 3.0), f(h), f(h - 1.0 / 3.0)]
}

/// 生成液态玻璃风格的彩色背景。
///
/// `t` 用于让光斑缓慢流动（秒），`hue` 为整体色相偏移（0..360）。
pub fn backdrop(width: usize, height: usize, t: f32, hue: f32) -> Image {
    let mut img = Image::new(width, height);
    // 光斑：(色相偏移, 半径系数, 中心 x/y 系数, 运动相位)
    let blobs: [(f32, f32, f32, f32, f32); 6] = [
        (0.0, 0.52, 0.18, 0.22, 0.0),
        (38.0, 0.44, 0.82, 0.18, 1.3),
        (-42.0, 0.50, 0.72, 0.82, 2.1),
        (16.0, 0.38, 0.30, 0.86, 3.4),
        (78.0, 0.30, 0.52, 0.45, 4.2),
        (-12.0, 0.34, 0.08, 0.62, 5.1),
    ];
    let aspect = width as f32 / height as f32;
    for y in 0..height {
        let ny = y as f32 / height as f32;
        for x in 0..width {
            let nx = x as f32 / width as f32;
            // 基底：浅色渐变（左上偏冷，右下偏暖）
            let base_l = 0.90 - 0.06 * ny + 0.02 * nx;
            let mut acc = [0f32; 3];
            let mut wsum = 0f32;
            for (dh, r, cx, cy, ph) in blobs.iter() {
                let bx = cx + 0.10 * (t * 0.35 + *ph).sin();
                let by = cy + 0.08 * (t * 0.27 + *ph * 1.7).cos();
                let dx = (nx - bx) * aspect;
                let dy = ny - by;
                let d2 = dx * dx + dy * dy;
                let rr = *r * *r;
                let w = (-d2 / rr * 2.4).exp();
                if w > 0.0005 {
                    let c = hsl_to_rgb(hue + dh, 0.62, 0.62 + 0.10 * (t * 0.2 + ph).sin());
                    acc[0] += c[0] * w;
                    acc[1] += c[1] * w;
                    acc[2] += c[2] * w;
                    wsum += w;
                }
            }
            // 基底色（非常浅的冷色）
            let base = hsl_to_rgb(hue + 205.0, 0.35, base_l);
            let mut rgb = [0f32; 3];
            for c in 0..3 {
                let blob = if wsum > 0.0 {
                    acc[c] / wsum.max(1.0)
                } else {
                    base[c]
                };
                // 混合：光斑覆盖基底，强度由光斑总权重决定
                let k = (wsum * 0.85).min(1.0);
                rgb[c] = base[c] * (1.0 - k) + blob * k;
            }
            let i = img.idx(x, y);
            img.data[i] = (rgb[0].clamp(0.0, 1.0) * 255.0) as u8;
            img.data[i + 1] = (rgb[1].clamp(0.0, 1.0) * 255.0) as u8;
            img.data[i + 2] = (rgb[2].clamp(0.0, 1.0) * 255.0) as u8;
            img.data[i + 3] = 255;
        }
    }
    img
}

/// 可分离盒式模糊（三次迭代近似高斯）。`radius` 为整数像素半径，0 表示不模糊。
pub fn blur(src: &Image, radius: usize) -> Image {
    if radius == 0 {
        return src.clone();
    }
    let mut cur = src.clone();
    for _ in 0..3 {
        cur = box_blur_h(&cur, radius);
        cur = box_blur_v(&cur, radius);
    }
    cur
}

fn box_blur_h(img: &Image, r: usize) -> Image {
    let mut out = Image::new(img.width, img.height);
    let w = img.width as i32;
    let win = (2 * r + 1) as f32;
    for y in 0..img.height {
        for x in 0..img.width {
            let mut acc = [0f32; 4];
            for k in -(r as i32)..=(r as i32) {
                let sx = (x as i32 + k).clamp(0, w - 1) as usize;
                let i = (y * img.width + sx) * 4;
                for c in 0..4 {
                    acc[c] += img.data[i + c] as f32;
                }
            }
            let o = out.idx(x, y);
            for c in 0..4 {
                out.data[o + c] = (acc[c] / win).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

fn box_blur_v(img: &Image, r: usize) -> Image {
    let mut out = Image::new(img.width, img.height);
    let h = img.height as i32;
    let win = (2 * r + 1) as f32;
    for y in 0..img.height {
        for x in 0..img.width {
            let mut acc = [0f32; 4];
            for k in -(r as i32)..=(r as i32) {
                let sy = (y as i32 + k).clamp(0, h - 1) as usize;
                let i = (sy * img.width + x) * 4;
                for c in 0..4 {
                    acc[c] += img.data[i + c] as f32;
                }
            }
            let o = out.idx(x, y);
            for c in 0..4 {
                out.data[o + c] = (acc[c] / win).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

/// 液态折射/扭曲：用平滑的正弦位移场采样原图，并叠加轻微色散（边缘像玻璃一样弯折并分色）。
///
/// - `strength`：最大位移像素数；
/// - `scale`：波纹频率（越大波纹越密）；
/// - `chroma`：色散强度（R/B 通道各反向偏移的比例，0 关闭）。
pub fn refract(src: &Image, strength: f32, scale: f32, chroma: f32) -> Image {
    let mut out = Image::new(src.width, src.height);
    let w = src.width as f32;
    let h = src.height as f32;
    for y in 0..src.height {
        let ny = y as f32 / h;
        for x in 0..src.width {
            let nx = x as f32 / w;
            // 平滑位移场：两个方向的低频正弦叠加
            let dx = strength
                * (((ny * scale * std::f32::consts::TAU) + 0.6 * (ny * scale * 14.0).sin()).sin()
                    + 0.4 * (nx * scale * 11.0 + ny * scale * 3.0).cos());
            let dy = strength
                * (((nx * scale * std::f32::consts::TAU) + 0.6 * (nx * scale * 13.0).cos()).cos()
                    - 0.4 * (ny * scale * 9.0 + nx * scale * 2.0).sin());
            let fx = x as f32 + dx;
            let fy = y as f32 + dy;
            let c_r = src.sample_bilinear(fx + chroma * dx, fy + chroma * dy);
            let c_g = src.sample_bilinear(fx, fy);
            let c_b = src.sample_bilinear(fx - chroma * dx, fy - chroma * dy);
            let i = out.idx(x, y);
            out.data[i] = c_r[0].round().clamp(0.0, 255.0) as u8;
            out.data[i + 1] = c_g[1].round().clamp(0.0, 255.0) as u8;
            out.data[i + 2] = c_b[2].round().clamp(0.0, 255.0) as u8;
            out.data[i + 3] = c_g[3].round().clamp(0.0, 255.0) as u8;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backdrop_size_and_alpha() {
        let img = backdrop(64, 40, 0.0, 220.0);
        assert_eq!(img.width, 64);
        assert_eq!(img.height, 40);
        assert_eq!(img.data.len(), 64 * 40 * 4);
        assert!(img.data.chunks(4).all(|p| p[3] == 255));
    }

    #[test]
    fn blur_keeps_constant_color() {
        let mut img = Image::new(16, 16);
        for p in img.data.chunks_mut(4) {
            p.copy_from_slice(&[10, 200, 30, 255]);
        }
        let out = blur(&img, 3);
        for p in out.data.chunks(4) {
            assert_eq!(p, &[10, 200, 30, 255]);
        }
    }

    #[test]
    fn blur_radius_zero_is_identity() {
        let img = backdrop(20, 12, 1.0, 120.0);
        let out = blur(&img, 0);
        assert_eq!(img.data, out.data);
    }

    #[test]
    fn refract_keeps_dimensions() {
        let img = backdrop(48, 32, 0.5, 260.0);
        let out = refract(&img, 2.5, 1.5, 0.25);
        assert_eq!(out.width, img.width);
        assert_eq!(out.height, img.height);
        assert!(out.data.chunks(4).all(|p| p[3] == 255));
    }

    #[test]
    fn refract_zero_strength_is_identity() {
        let img = backdrop(24, 16, 0.0, 180.0);
        let out = refract(&img, 0.0, 1.0, 0.0);
        assert_eq!(img.data, out.data);
    }
}
