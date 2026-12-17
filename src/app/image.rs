use super::*;
impl App {
    pub fn compare_image(&mut self) -> Result<(), String> {
        use ratatui::{
            style::{Color, Stylize},
            text::{Line, Span},
        };
        use std::{
            ffi::OsString,
            io::{Cursor, Read},
        };
        let file = self
            .visible
            .get(self.selected)
            .ok_or("Select a changed image.")?;
        let status = self.status.as_ref().ok_or("Open a repository.")?;
        if file.conflict {
            return Err("Resolve this conflict first.".into());
        }
        let mut body = format!("{:?} • {:?}\n", self.kind, file.path);
        self.images = Default::default();
        const LIMIT: u64 = 8 << 20;
        for (i, label) in (if self.kind == Kind::Staged {
            ["HEAD", "Index"]
        } else {
            ["Index", "Worktree"]
        })
        .into_iter()
        .enumerate()
        {
            let bytes = if label == "Worktree" {
                let target = self.root.join(&file.path);
                if target.is_symlink() || !target.is_file() {
                    body.push_str("Worktree • no regular file\n");
                    continue;
                }
                let mut bytes = vec![];
                std::fs::File::open(target)
                    .and_then(|f| f.take(LIMIT + 1).read_to_end(&mut bytes))
                    .map_err(|_| "Cannot read image.")?;
                bytes
            } else {
                let mut object = OsString::from(if label == "HEAD" { "HEAD:" } else { ":" });
                object.push(if label == "HEAD" {
                    file.old.as_ref().unwrap_or(&file.path)
                } else {
                    &file.path
                });
                let Ok(bytes) = crate::git::run_git(
                    &self.root,
                    &[OsString::from("cat-file"), "blob".into(), object],
                    None,
                    LIMIT,
                ) else {
                    body.push_str(&format!("{label} • absent or over 8 MiB\n"));
                    continue;
                };
                bytes
            };
            if bytes.len() as u64 > LIMIT {
                body.push_str("Worktree • over 8 MiB\n");
                continue;
            }
            let mut reader = ::image::ImageReader::new(Cursor::new(&bytes))
                .with_guessed_format()
                .map_err(|_| "Unknown format.")?;
            let mut limits = ::image::Limits::default();
            limits.max_image_width = Some(8192);
            limits.max_image_height = Some(8192);
            limits.max_alloc = Some(64 << 20);
            reader.limits(limits);
            let Ok(image) = reader.decode() else {
                body.push_str(&format!(
                    "{label} • {} bytes, unsupported format or dimensions\n",
                    bytes.len()
                ));
                continue;
            };
            body.push_str(&format!(
                "{label} • {}×{} • {} bytes\n",
                image.width(),
                image.height(),
                bytes.len()
            ));
            let thumb = image.thumbnail(36, 28).to_rgba8();
            let color = |x, y| {
                if y >= thumb.height() || thumb.get_pixel(x, y)[3] < 128 {
                    Color::Reset
                } else {
                    let [r, g, b, _] = thumb.get_pixel(x, y).0;
                    Color::Rgb(r, g, b)
                }
            };
            for y in (0..thumb.height()).step_by(2) {
                self.images[i].push(Line::from(
                    (0..thumb.width())
                        .map(|x| Span::raw("▀").fg(color(x, y)).bg(color(x, y + 1)))
                        .collect::<Vec<_>>(),
                ))
            }
        }
        self.page = 0;
        self.review = Some(crate::workflow::Review {
            root: self.root.clone(),
            status: status.clone(),
            title: "Image".into(),
            body,
            steps: vec![],
            guard: vec![],
        });
        Ok(())
    }
}
