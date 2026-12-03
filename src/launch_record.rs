//! Records the application's own presented client-area pixels for bounded launch review.
use std::{
    fs::File,
    io::{BufWriter, Write},
    path::Path,
    time::Duration,
};

// Keep capture I/O off the presentation path and bound storage even on high-DPI screens.
const MAX_PIXEL_BYTES: usize = 240 * 1024 * 1024;

struct Frame {
    micros: u64,
    width: u32,
    height: u32,
    splash: bool,
    pixels: Vec<[u8; 4]>,
}

pub struct LaunchRecord {
    file: File,
    frames: Vec<Frame>,
    pixel_bytes: usize,
}

impl LaunchRecord {
    pub fn open(path: &Path) -> Result<Self, String> {
        if !path.is_absolute() || path.extension().is_none_or(|ext| ext != "frames") {
            return Err("Launch recording expects a new absolute .frames file.".into());
        }
        let file = File::create_new(path).map_err(|e| e.to_string())?;
        Ok(Self {
            file,
            frames: Vec::with_capacity(120),
            pixel_bytes: 0,
        })
    }

    pub fn frame(
        &mut self,
        elapsed: Duration,
        splash: bool,
        [width, height]: [u32; 2],
        bitmap: &[[u8; 4]],
    ) -> Result<(), String> {
        self.pixel_bytes += bitmap.as_flattened().len();
        if self.frames.len() >= 160 || self.pixel_bytes > MAX_PIXEL_BYTES {
            return Err("Launch recording exceeded its frame or buffer limit.".into());
        }
        self.frames.push(Frame {
            micros: elapsed.as_micros() as u64,
            width,
            height,
            splash,
            pixels: bitmap.to_vec(),
        });
        Ok(())
    }

    pub fn finish(self) -> Result<(), String> {
        let mut stream = BufWriter::new(self.file);
        stream.write_all(b"WBLFRAME").map_err(|e| e.to_string())?;
        for frame in self.frames {
            stream
                .write_all(&frame.micros.to_le_bytes())
                .and_then(|()| stream.write_all(&frame.width.to_le_bytes()))
                .and_then(|()| stream.write_all(&frame.height.to_le_bytes()))
                .and_then(|()| stream.write_all(&[u8::from(frame.splash)]))
                .and_then(|()| stream.write_all(frame.pixels.as_flattened()))
                .map_err(|e| e.to_string())?;
        }
        stream.flush().map_err(|e| e.to_string())
    }
}
