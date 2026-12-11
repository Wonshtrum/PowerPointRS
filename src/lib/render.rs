use std::fmt;

use crate::Color;

pub trait PixelStore {
    type Brush;
}

impl PixelStore for Color {
    type Brush = Color;
}

pub struct Canvas<Pixel = Color>
where
    Pixel: PixelStore,
{
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<Pixel>,
}

#[derive(Clone, Copy)]
pub enum CharTerm<C = Color> {
    Full(C),
    Split(C, C),
    Char(u8, C),
}
impl<C: Copy> PixelStore for CharTerm<C> {
    type Brush = C;
}

pub trait CanvasStore<Pixel: PixelStore> {
    fn new(width: usize, height: usize, background: Pixel::Brush) -> Self;
    fn fill(&mut self, background: Pixel::Brush);
    fn set_pixel(&mut self, x: usize, y: usize, pixel: Pixel::Brush);
    fn fill_rect(
        &mut self,
        x: isize,
        y: isize,
        w: isize,
        h: isize,
        pixel: Pixel::Brush,
        text: Option<&str>,
    );
}

impl<Pixel: Copy + PixelStore<Brush = Pixel>> CanvasStore<Pixel> for Canvas<Pixel> {
    fn new(width: usize, height: usize, background: Pixel) -> Self {
        Self {
            width,
            height,
            pixels: vec![background; width * height],
        }
    }
    fn fill(&mut self, background: Pixel) {
        self.pixels.fill(background);
    }
    fn set_pixel(&mut self, x: usize, y: usize, pixel: Pixel) {
        self.pixels[y * self.width + x] = pixel;
    }
    fn fill_rect(
        &mut self,
        x: isize,
        y: isize,
        w: isize,
        h: isize,
        pixel: Pixel,
        _text: Option<&str>,
    ) {
        let x1 = x.clamp(0, self.width as isize) as usize;
        let y1 = y.clamp(0, self.height as isize) as usize;
        let x2 = (x + w).clamp(0, self.width as isize) as usize;
        let y2 = (y + h).clamp(0, self.height as isize) as usize;
        for y in y1..y2 {
            let line = y * self.width;
            for x in x1..x2 {
                unsafe { *self.pixels.get_unchecked_mut(line + x) = pixel };
            }
        }
    }
}

impl<C: Copy + Eq> CanvasStore<CharTerm<C>> for Canvas<CharTerm<C>> {
    fn new(width: usize, height: usize, background: C) -> Self {
        Self {
            width,
            height,
            pixels: vec![CharTerm::Full(background); width * height.div_ceil(2)],
        }
    }
    fn fill(&mut self, background: C) {
        self.pixels.fill(CharTerm::Full(background));
    }
    fn set_pixel(&mut self, x: usize, y: usize, color: C) {
        let i = y % 2;
        let y = y / 2;
        let pixel = &mut self.pixels[y * self.width + x];
        match pixel {
            CharTerm::Char(_, c) | CharTerm::Full(c) if *c == color => {}
            CharTerm::Char(_, c) | CharTerm::Full(c) => {
                *pixel = if i == 0 {
                    CharTerm::Split(color, *c)
                } else {
                    CharTerm::Split(*c, color)
                }
            }
            CharTerm::Split(a, b) => {
                if i == 0 {
                    if *b == color {
                        *pixel = CharTerm::Full(color);
                    } else {
                        *a = color;
                    }
                } else {
                    if *a == color {
                        *pixel = CharTerm::Full(color);
                    } else {
                        *b = color;
                    }
                }
            }
        }
    }
    fn fill_rect(&mut self, x: isize, y: isize, w: isize, h: isize, color: C, text: Option<&str>) {
        let x1 = x.clamp(0, self.width as isize) as usize;
        let y1 = y.clamp(0, self.height as isize) as usize;
        let x2 = (x + w).clamp(0, self.width as isize) as usize;
        let y2 = (y + h).clamp(0, self.height as isize) as usize;
        let mut i = 0;
        let bytes = text.map_or_default(str::as_bytes);
        for y in y1..y2 {
            if y % 2 == 0 && y + 1 < y2 {
                let line = (y / 2) * self.width;
                for x in x1..x2 {
                    let pixel = if let Some(ch) = bytes.get(i) {
                        CharTerm::Char(*ch, color)
                    } else {
                        CharTerm::Full(color)
                    };
                    unsafe { *self.pixels.get_unchecked_mut(line + x) = pixel };
                    i += 1;
                }
            } else if y + 2 == 1 && y > y1 {
                continue;
            }
            for x in x1..x2 {
                self.set_pixel(x, y, color);
            }
        }
    }
}

impl fmt::Display for Canvas<Color> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for y in 0..(self.height / 2) {
            let line_top = y * 2 * self.width;
            let line_bot = (y * 2 + 1) * self.width;
            for x in 0..self.width {
                unsafe {
                    let Color {
                        r: r_bg,
                        g: g_bg,
                        b: b_bg,
                    } = self.pixels.get_unchecked(line_top + x);
                    let Color {
                        r: r_fg,
                        g: g_fg,
                        b: b_fg,
                    } = self.pixels.get_unchecked(line_bot + x);
                    f.write_fmt(format_args!(
                        "\x1b[48;2;{r_bg};{g_bg};{b_bg};38;2;{r_fg};{g_fg};{b_fg}m▄"
                    ))?;
                }
            }
            f.write_str("\x1b[0m\n")?;
        }
        Ok(())
    }
}

impl fmt::Display for Canvas<CharTerm<Color>> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for y in 0..(self.height.div_ceil(2)) {
            for x in 0..self.width {
                let pixel = unsafe { self.pixels.get_unchecked(self.width * y + x) };
                match pixel {
                    CharTerm::Full(Color { r, g, b }) => {
                        f.write_fmt(format_args!("\x1b[48;2;{r};{g};{b}m "))?
                    }
                    CharTerm::Char(ch, Color { r, g, b }) => {
                        let fg = if (*r as usize) * 3 + (*g as usize) * 6 + (*b as usize) > 255 * 5
                        {
                            39
                        } else {
                            37
                        };
                        f.write_fmt(format_args!("\x1b[48;2;{r};{g};{b};{fg};1m{}", *ch as char))?
                    }
                    CharTerm::Split(
                        Color {
                            r: r_bg,
                            g: g_bg,
                            b: b_bg,
                        },
                        Color {
                            r: r_fg,
                            g: g_fg,
                            b: b_fg,
                        },
                    ) => f.write_fmt(format_args!(
                        "\x1b[48;2;{r_bg};{g_bg};{b_bg};38;2;{r_fg};{g_fg};{b_fg}m▄"
                    ))?,
                }
            }
            f.write_str("\x1b[0m\n")?;
        }
        Ok(())
    }
}
