//! Animated GIF and MP4 (H.264) export.
use crate::anim::{sample, times};
use crate::model::{Board, Project};
use crate::raster::{Canvas, Images};
use crate::scene::{Opts, caption, ground, objects};
use crate::view::{Camera, View};
use tiny_skia::Pixmap;

pub struct Movie<'a> {
    pub project: &'a Project,
    pub board: &'a Board,
    pub w: u32,
    pub h: u32,
    pub fps: u32,
    /// 3D camera, or the flat plan.
    pub camera: Option<Camera>,
    pub captions: bool,
    images: Images,
    base: Option<Pixmap>,
}

/// Return `false` from the callback to stop the export.
pub type Progress<'a> = &'a mut dyn FnMut(f32) -> bool;

impl<'a> Movie<'a> {
    pub fn new(project: &'a Project, board: &'a Board, size: (u32, u32), fps: u32, camera: Option<Camera>) -> Self {
        let mut m = Movie {
            project,
            board,
            w: (size.0.clamp(64, 3840) / 2) * 2,
            h: (size.1.clamp(64, 2160) / 2) * 2,
            fps: fps.clamp(1, 60),
            camera,
            captions: true,
            images: Images::new(project),
            base: None,
        };
        let mut c = Canvas::new(m.w, m.h);
        c.draw(&ground(board, &m.view()), &m.images);
        m.base = Some(c.map);
        m
    }

    fn view(&self) -> View {
        let (w, h) = (self.w as f32, self.h as f32);
        match &self.camera {
            Some(c) => View::camera(c, w, h),
            None => View::flat(self.board, w, h, 1.0, Default::default()),
        }
    }

    pub fn count(&self) -> usize {
        // Hold the last picture for half a second so loops do not feel cut off.
        ((times(self.board).1 + 0.5) * self.fps as f32).ceil() as usize
    }

    pub fn picture(&self, t: f32) -> image::RgbaImage {
        let mut c = Canvas::new(self.w, self.h);
        if let Some(b) = &self.base {
            c.stamp(b);
        }
        let opt = Opts { time: t, ..Default::default() };
        c.draw(&objects(self.project, self.board, &sample(self.board, t), &self.view(), &opt), &self.images);
        if self.captions {
            c.draw(&caption(self.caption_at(t), self.w as f32, self.h as f32), &self.images);
        }
        c.into_image()
    }

    pub fn caption_at(&self, t: f32) -> &str {
        caption_at(self.board, t)
    }

    /// Render in parallel batches, handing pictures over in order.
    fn each<T: Send>(
        &self,
        work: impl Fn(image::RgbaImage) -> T + Sync,
        mut take: impl FnMut(T) -> Result<(), String>,
        progress: Progress,
    ) -> Result<(), String> {
        let n = self.count();
        let batch = if cfg!(target_arch = "wasm32") {
            1
        } else {
            // Leave a core free so the app stays responsive.
            std::thread::available_parallelism().map_or(2, |c| c.get().saturating_sub(1).clamp(1, 16))
        };
        let mut i = 0;
        while i < n {
            let end = (i + batch).min(n);
            let run = |k: usize| work(self.picture(k as f32 / self.fps as f32));
            let done: Vec<T> = if batch == 1 {
                (i..end).map(run).collect()
            } else {
                std::thread::scope(|s| {
                    let run = &run;
                    let jobs: Vec<_> = (i..end).map(|k| s.spawn(move || run(k))).collect();
                    jobs.into_iter().map(|j| j.join().expect("render thread")).collect()
                })
            };
            for d in done {
                take(d)?;
            }
            i = end;
            if !progress(i as f32 / n as f32) {
                return Err("cancelled".into());
            }
        }
        Ok(())
    }

    pub fn gif(&self, progress: Progress) -> Result<Vec<u8>, String> {
        let mut out = vec![];
        let mut enc =
            gif::Encoder::new(&mut out, self.w as u16, self.h as u16, &[]).map_err(|e| e.to_string())?;
        enc.set_repeat(gif::Repeat::Infinite).map_err(|e| e.to_string())?;
        let (w, h) = (self.w as u16, self.h as u16);
        // GIF time is in hundredths; carry the remainder so playback speed stays right.
        let (mut shown, mut i) = (0u32, 0u32);
        let fps = self.fps;
        self.each(
            |img| gif::Frame::from_rgba_speed(w, h, &mut img.into_raw(), 12),
            |mut f| {
                i += 1;
                let until = i * 100 / fps;
                f.delay = (until - shown) as u16;
                shown = until;
                enc.write_frame(&f).map_err(|e| e.to_string())
            },
            progress,
        )?;
        drop(enc);
        Ok(out)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn mp4(&self, progress: Progress) -> Result<Vec<u8>, String> {
        use openh264::encoder::*;
        use openh264::formats::{RgbaSliceU8, YUVBuffer};
        let pixels = (self.w * self.h) as f32;
        let cfg = EncoderConfig::new()
            .bitrate(BitRate::from_bps((pixels * self.fps as f32 * 0.14).clamp(1.5e6, 24.0e6) as u32))
            .max_frame_rate(FrameRate::from_hz(self.fps as f32))
            .skip_frames(false)
            .intra_frame_period(IntraFramePeriod::from_num_frames(self.fps * 2));
        let api = openh264::OpenH264API::from_source();
        let mut enc = Encoder::with_api_config(api, cfg).map_err(|e| e.to_string())?;
        let mut mux = Mux { w: self.w as u16, h: self.h as u16, fps: self.fps, ..Default::default() };
        let dim = (self.w as usize, self.h as usize);
        self.each(
            |img| YUVBuffer::from_rgba8_source(RgbaSliceU8::new(img.as_raw(), dim)),
            |yuv| {
                let bits = enc.encode(&yuv).map_err(|e| e.to_string())?;
                mux.push(&bits.to_vec());
                Ok(())
            },
            progress,
        )?;
        mux.finish()
    }
}

pub fn caption_at(b: &Board, t: f32) -> &str {
    let (at, _) = times(b);
    // A frame's caption shows while moving into it and while holding it.
    let mut i = at.iter().position(|a| t <= *a).unwrap_or(b.frames.len() - 1);
    if i > 0 && t <= at[i - 1] + b.frames[i - 1].hold {
        i -= 1;
    }
    &b.frames[i].caption
}

/// Writes H.264 samples into an MP4 container.
#[derive(Default)]
struct Mux {
    w: u16,
    h: u16,
    fps: u32,
    sps: Vec<u8>,
    pps: Vec<u8>,
    data: Vec<u8>,
    sizes: Vec<u32>,
    keys: Vec<u32>,
}

fn atom(name: &[u8; 4], parts: &[&[u8]]) -> Vec<u8> {
    let len = 8 + parts.iter().map(|p| p.len()).sum::<usize>();
    let mut v = (len as u32).to_be_bytes().to_vec();
    v.extend(name);
    parts.iter().for_each(|p| v.extend(*p));
    v
}

fn words(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|v| v.to_be_bytes()).collect()
}

/// Split an Annex B stream at its start codes.
fn nals(b: &[u8]) -> Vec<&[u8]> {
    let mut starts = vec![];
    let mut i = 0;
    while i + 3 <= b.len() {
        if b[i] == 0 && b[i + 1] == 0 && b[i + 2] == 1 {
            starts.push(i + 3);
            i += 3;
        } else {
            i += 1;
        }
    }
    (0..starts.len())
        .map(|k| {
            let end = starts.get(k + 1).map_or(b.len(), |e| e - 3);
            let mut s = &b[starts[k]..end];
            while s.last() == Some(&0) {
                s = &s[..s.len() - 1];
            }
            s
        })
        .filter(|s| !s.is_empty())
        .collect()
}

impl Mux {
    fn push(&mut self, stream: &[u8]) {
        let before = self.data.len();
        let mut key = false;
        for n in nals(stream) {
            match n[0] & 31 {
                7 => self.sps = n.to_vec(),
                8 => self.pps = n.to_vec(),
                t => {
                    key |= t == 5;
                    self.data.extend((n.len() as u32).to_be_bytes());
                    self.data.extend(n);
                }
            }
        }
        self.sizes.push((self.data.len() - before) as u32);
        if key {
            self.keys.push(self.sizes.len() as u32);
        }
    }

    fn finish(self) -> Result<Vec<u8>, String> {
        if self.sps.len() < 4 || self.pps.is_empty() || self.sizes.is_empty() {
            return Err("encoder produced no video".into());
        }
        let n = self.sizes.len() as u32;
        let (scale, len) = (self.fps * 100, n * 100);
        let matrix = words(&[0x10000, 0, 0, 0, 0x10000, 0, 0, 0, 0x40000000]);
        let ftyp = atom(b"ftyp", &[b"isom", &words(&[0x200]), b"isomiso2avc1mp41"]);
        let mdat = atom(b"mdat", &[&self.data]);
        let mvhd = atom(b"mvhd", &[
            &words(&[0, 0, 0, scale, len, 0x10000, 0x0100_0000, 0, 0]), &matrix, &words(&[0, 0, 0, 0, 0, 0, 2]),
        ]);
        let tkhd = atom(b"tkhd", &[
            &words(&[3, 0, 0, 1, 0, len, 0, 0, 0, 0]), &matrix, &words(&[(self.w as u32) << 16, (self.h as u32) << 16]),
        ]);
        let mdhd = atom(b"mdhd", &[&words(&[0, 0, 0, scale, len, 0x55C4_0000])]);
        let hdlr = atom(b"hdlr", &[&words(&[0, 0]), b"vide", &words(&[0, 0, 0]), b"Video\0"]);
        let avcc = atom(b"avcC", &[
            &[1, self.sps[1], self.sps[2], self.sps[3], 0xFF, 0xE1],
            &(self.sps.len() as u16).to_be_bytes(), &self.sps, &[1],
            &(self.pps.len() as u16).to_be_bytes(), &self.pps,
        ]);
        let avc1 = atom(b"avc1", &[
            &[0, 0, 0, 0, 0, 0, 0, 1], &[0; 16], &self.w.to_be_bytes(), &self.h.to_be_bytes(),
            &words(&[0x480000, 0x480000, 0]), &[0, 1], &[0; 32], &[0, 24, 0xFF, 0xFF], &avcc,
        ]);
        let mut stss = words(&[0, self.keys.len() as u32]);
        stss.extend(words(&self.keys));
        let mut stsz = words(&[0, 0, n]);
        stsz.extend(words(&self.sizes));
        let stbl = atom(b"stbl", &[
            &atom(b"stsd", &[&words(&[0, 1]), &avc1]),
            &atom(b"stts", &[&words(&[0, 1, n, 100])]),
            &atom(b"stss", &[&stss]),
            &atom(b"stsc", &[&words(&[0, 1, 1, n, 1])]),
            &atom(b"stsz", &[&stsz]),
            &atom(b"stco", &[&words(&[0, 1, ftyp.len() as u32 + 8])]),
        ]);
        let dinf = atom(b"dinf", &[&atom(b"dref", &[&words(&[0, 1]), &atom(b"url ", &[&words(&[1])])])]);
        let minf = atom(b"minf", &[&atom(b"vmhd", &[&words(&[1, 0, 0])]), &dinf, &stbl]);
        let trak = atom(b"trak", &[&tkhd, &atom(b"mdia", &[&mdhd, &hdlr, &minf])]);
        let mut out = ftyp;
        out.extend(mdat);
        out.extend(atom(b"moov", &[&mvhd, &trak]));
        Ok(out)
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::samples;
    use crate::sports::Sport;

    #[test]
    fn mp4_decodes_back_to_the_right_picture() {
        let p = samples::demo(Sport::Football, |k| k.to_string());
        let mut b = p.boards[1].clone();
        b.frames.truncate(2);
        b.frames[1].travel = 0.5;
        let m = Movie::new(&p, &b, (320, 201), 10, None);
        assert_eq!((m.w, m.h), (320, 200));
        let mut last = 0.0;
        let v = m.mp4(&mut |f| { last = f; true }).unwrap();
        assert_eq!(last, 1.0);
        assert_eq!(&v[4..8], b"ftyp");
        // Walk the top-level atoms: sizes must add up exactly.
        let (mut at, mut names) = (0, vec![]);
        while at < v.len() {
            let len = u32::from_be_bytes(v[at..at + 4].try_into().unwrap()) as usize;
            names.push(v[at + 4..at + 8].to_vec());
            at += len;
        }
        assert_eq!(at, v.len());
        assert_eq!(names, [b"ftyp", b"mdat", b"moov"]);
        // Decode the first sample from the raw encoder settings stored in the file.
        let find = |n: &[u8]| v.windows(4).position(|w| w == n).unwrap();
        let a = find(b"avcC") + 4;
        let sl = u16::from_be_bytes([v[a + 6], v[a + 7]]) as usize;
        let sps = &v[a + 8..a + 8 + sl];
        let pl = u16::from_be_bytes([v[a + 9 + sl], v[a + 10 + sl]]) as usize;
        let pps = &v[a + 11 + sl..a + 11 + sl + pl];
        let d = find(b"mdat") + 4;
        let nl = u32::from_be_bytes(v[d..d + 4].try_into().unwrap()) as usize;
        let mut annex = vec![];
        for n in [sps, pps, &v[d + 4..d + 4 + nl]] {
            annex.extend([0, 0, 0, 1]);
            annex.extend(n);
        }
        let mut dec = openh264::decoder::Decoder::new().unwrap();
        let img = dec.decode(&annex).unwrap().expect("a picture");
        use openh264::formats::YUVSource;
        assert_eq!(img.dimensions(), (320, 200));
        let mut rgb = vec![0; 320 * 200 * 3];
        img.write_rgb8(&mut rgb);
        let want = m.picture(0.0);
        let err: u64 = want.pixels().enumerate().map(|(i, p)| p[1].abs_diff(rgb[i * 3 + 1]) as u64).sum();
        assert!(err / (320 * 200) < 12, "average error {}", err / (320 * 200));
    }

    #[test]
    fn gif_has_every_frame_and_the_right_length() {
        let p = samples::demo(Sport::Basketball, |k| k.to_string());
        let mut b = p.boards[1].clone();
        b.frames.truncate(2);
        b.frames[1].travel = 0.5;
        b.frames[1].hold = 0.0;
        b.frames[0].hold = 0.0;
        let m = Movie::new(&p, &b, (160, 100), 12, None);
        let g = m.gif(&mut |_| true).unwrap();
        let mut d = gif::DecodeOptions::new().read_info(&g[..]).unwrap();
        let (mut n, mut cs) = (0, 0);
        while let Some(f) = d.read_next_frame().unwrap() {
            n += 1;
            cs += f.delay;
        }
        assert_eq!(n, m.count());
        assert_eq!(cs, 100);
        assert_eq!(m.gif(&mut |_| false).unwrap_err(), "cancelled");
    }

    #[test]
    fn captions_follow_frames() {
        let mut b = Board::new(1, "", Sport::Football, true);
        b.add_frame(0);
        b.frames[0].hold = 1.0;
        b.frames[0].caption = "a".into();
        b.frames[1].caption = "b".into();
        assert_eq!([0.0, 0.9, 1.5, 9.0].map(|t| caption_at(&b, t)), ["a", "a", "b", "b"]);
    }
}
