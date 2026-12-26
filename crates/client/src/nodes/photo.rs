//! The picture of photo mode (`game/photo.rs`, rules in `logic/photo`): a 640x360 view of its own that
//! shows the world's view through the chosen look, with the frame over it. The screen shows it in place of
//! the world, and the file is what is in it, so the two are the same.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread::JoinHandle;

use godot::classes::canvas_item::TextureFilter;
use godot::classes::control::MouseFilter;
use godot::classes::image::Format;
use godot::classes::sub_viewport::UpdateMode;
use godot::classes::viewport::DefaultCanvasItemTextureFilter;
use godot::classes::{
    DisplayServer, Image, ImageTexture, Label, Node, Os, ProjectSettings, ShaderMaterial,
    SubViewport, TextureRect,
};
use godot::global::{HorizontalAlignment, VerticalAlignment};
use godot::prelude::*;

use super::{display, theme};
use crate::logic::photo::file::{self, FOLDER, Place, Saved};
use crate::logic::photo::{Camera, Frame, Grade, H, W};

const FONT: &str = "res://assets/fonts/pixel_font_regular.png";
const FONT_TITLE: &str = "res://assets/fonts/pixel_font_bold.png";

fn rgb(c: u32) -> Color {
    Color::from_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, 255)
}

pub fn headless() -> bool {
    DisplayServer::singleton().get_name() == "headless"
}

/// The view, up for as long as photo mode is open.
pub struct Picture {
    sv: Gd<SubViewport>,
    material: Gd<ShaderMaterial>,
    over: Gd<TextureRect>,
    caption: Gd<Label>,
    frame: Option<Frame>,
}

impl Picture {
    /// Adds it under `parent` and puts it on the screen.
    pub fn new(parent: &mut Gd<Node>, place: &str) -> Self {
        let mut sv = SubViewport::new_alloc();
        sv.set_name("PhotoView");
        sv.set_size(Vector2i::new(W, H));
        sv.set_disable_3d(true);
        sv.set_disable_input(true);
        sv.set_default_canvas_item_texture_filter(DefaultCanvasItemTextureFilter::NEAREST);
        sv.set_update_mode(UpdateMode::ALWAYS);
        let full = |name: &str| {
            let mut t = TextureRect::new_alloc();
            t.set_name(name);
            t.set_size(Vector2::new(W as f32, H as f32));
            t.set_texture_filter(TextureFilter::NEAREST);
            t.set_mouse_filter(MouseFilter::IGNORE);
            t
        };
        let mut under = full("World");
        if let Some(t) = display::world_viewport().and_then(|v| v.get_texture()) {
            under.set_texture(&t);
        }
        let material = super::fx::shader_material("res://shaders/photo.gdshader");
        under.set_material(&material);
        sv.add_child(&under);
        let over = full("Frame");
        sv.add_child(&over);
        let mut caption = Label::new_alloc();
        caption.set_text(place);
        caption.set_vertical_alignment(VerticalAlignment::CENTER);
        caption.set_visible(false);
        sv.add_child(&caption);
        parent.add_child(&sv);
        display::show_instead(sv.get_texture().map(|t| t.upcast()));
        Self {
            sv,
            material,
            over,
            caption,
            frame: None,
        }
    }

    pub fn set_camera(&mut self, c: &Camera) {
        let (x, y) = c.offset();
        let m = &mut self.material;
        m.set_shader_parameter("zoom", &f32::from(c.zoom).to_variant());
        m.set_shader_parameter("offset", &Vector2::new(x as f32, y as f32).to_variant());
    }

    pub fn set_grade(&mut self, g: &Grade) {
        let v3 = |v: [f32; 3]| Vector3::new(v[0], v[1], v[2]).to_variant();
        for (k, v) in [
            ("colour", g.colour.to_variant()),
            ("black", v3(g.black)),
            ("white", v3(g.white)),
            ("gamma", g.gamma.to_variant()),
            ("dark", v3(g.dark)),
            ("light", v3(g.light)),
            ("tint", g.tint.to_variant()),
        ] {
            self.material.set_shader_parameter(k, &v);
        }
    }

    pub fn set_frame(&mut self, f: Frame) {
        if self.frame == Some(f) {
            return;
        }
        self.frame = Some(f);
        self.over.set_visible(f != Frame::None);
        let bytes = PackedByteArray::from(&f.paint()[..]);
        if f != Frame::None
            && let Some(i) = Image::create_from_data(W, H, false, Format::RGBA8, &bytes)
            && let Some(t) = ImageTexture::create_from_image(&i)
        {
            self.over.set_texture(&t);
        }
        let l = &mut self.caption;
        l.set_visible(f.caption().is_some());
        let Some(c) = f.caption() else { return };
        // (The pixel font at every setting: it is a part of the picture.)
        let (font, size) = if c.large {
            (FONT_TITLE, theme::FONT_TITLE)
        } else {
            (FONT, theme::FONT)
        };
        if let Some(f) = theme::font_file(font) {
            l.add_theme_font_override("font", &f);
        }
        l.add_theme_font_size_override("font_size", size);
        l.add_theme_color_override("font_color", rgb(c.colour));
        l.set_horizontal_alignment(if c.middle {
            HorizontalAlignment::CENTER
        } else {
            HorizontalAlignment::LEFT
        });
        let [x, y, w, h] = c.at.map(|v| v as f32);
        l.set_position(Vector2::new(x, y));
        l.set_size(Vector2::new(w, h));
    }

    /// What is in the picture now, three bytes a pixel. (`None`: nothing is drawn, without a window.)
    pub fn pixels(&self) -> Option<Vec<u8>> {
        if headless() {
            return None;
        }
        let mut img = self.sv.get_texture()?.get_image()?;
        img.convert(Format::RGB8);
        (img.get_width() == W && img.get_height() == H).then(|| img.get_data().to_vec())
    }

    /// The world's own view is on the screen again.
    pub fn free(&mut self) {
        display::show_instead(None);
        self.sv.queue_free();
    }
}

/// The player's own folder: its name is no business of the page.
pub fn home() -> Option<PathBuf> {
    ["HOME", "USERPROFILE"]
        .iter()
        .find_map(|k| std::env::var_os(k).filter(|v| !v.is_empty()))
        .map(PathBuf::from)
}

/// The folders for photos, the best one first.
fn folders() -> Vec<(Place, PathBuf)> {
    let data = ProjectSettings::singleton()
        .globalize_path("user://photos")
        .to_string();
    let data = (Place::Data, PathBuf::from(data));
    if let Some(d) = super::arg_value("--photo-dir").filter(|d| !d.is_empty()) {
        return vec![(Place::Given, PathBuf::from(d)), data];
    }
    let of_system = Os::singleton()
        .get_system_dir(godot::classes::os::SystemDir::PICTURES)
        .to_string();
    let mut all = Vec::new();
    if !of_system.is_empty() {
        all.push((Place::Pictures, PathBuf::from(of_system).join(FOLDER)));
    }
    all.push(data);
    all
}

/// A photo being written, on a thread of its own.
pub struct Writing {
    done: Receiver<Result<Saved, String>>,
    thread: Option<JoinHandle<()>>,
}

impl Writing {
    pub fn start(rgb: Vec<u8>, times: u32) -> Self {
        let stamp = godot::classes::Time::singleton()
            .get_datetime_string_from_system()
            .to_string();
        let dirs = folders();
        let (to, done) = channel();
        let thread = std::thread::spawn(move || {
            let size = (W as u32, H as u32);
            to.send(file::save(&dirs, &stamp, &rgb, size, times)).ok();
        });
        Self {
            done,
            thread: Some(thread),
        }
    }

    /// How it went, once it has.
    pub fn poll(&self) -> Option<Result<Saved, String>> {
        match self.done.try_recv() {
            Ok(r) => Some(r),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("the writer stopped".into())),
        }
    }
}

/// (Quitting waits for the file.)
impl Drop for Writing {
    fn drop(&mut self) {
        if let Some(t) = self.thread.take() {
            t.join().ok();
        }
    }
}

/// Shows the file in the system's file manager.
pub fn show_folder(s: &Saved) {
    if headless() {
        godot_print!("[photo] open folder: {} (no window)", s.place.id());
        return;
    }
    let path = s.path.to_string_lossy().into_owned();
    let e = Os::singleton()
        .shell_show_in_file_manager_ex(&path)
        .open_folder(false)
        .done();
    godot_print!("[photo] open folder: {} ({e:?})", s.place.id());
}
