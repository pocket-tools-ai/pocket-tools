use std::time::Duration;

use base64::{Engine, prelude::BASE64_STANDARD};
use resvg::{
    tiny_skia::{Pixmap, Transform},
    usvg::{FontdbResolver, ImageHrefResolver, Options, Resolvers, Tree, fontdb},
};
use tool::ToolId;
use tools_runtime::ToolsRuntime;

const SIDE_IN_PIXELS: u32 = 192;
const MAX_NESTING: u32 = 64;
/// Someone else's drawing may take forever, and the notification can't wait for it.
const DRAWING_LIMIT: Duration = Duration::from_secs(3);

/// A PNG in base64: Android shows no SVG in a notification.
pub async fn tool_icon_as_base64_png(tools: &ToolsRuntime, tool_id: ToolId) -> Option<String> {
    let svg = tools.tool_icon(tool_id).await?;
    let drawing = tauri::async_runtime::spawn_blocking(move || draw_as_png(&svg));
    match tokio::time::timeout(DRAWING_LIMIT, drawing).await {
        Ok(Ok(Ok(png))) => Some(BASE64_STANDARD.encode(png)),
        Ok(Ok(Err(problem))) => {
            log::warn!("The icon of {tool_id} could not be drawn: {problem}");
            None
        }
        Ok(Err(_)) | Err(_) => {
            log::warn!("The icon of {tool_id} took too long to draw, or broke what draws it");
            None
        }
    }
}

fn draw_as_png(svg: &[u8]) -> Result<Vec<u8>, String> {
    let options = Options {
        max_depth: MAX_NESTING,
        ..Options::default()
    };
    let fonts = FontdbResolver::new(android_fonts);
    let resolvers = Resolvers {
        image_href: ImageHrefResolver {
            // By default it reads whatever file of the phone the drawing names.
            resolve_string: Box::new(|_, _, _| None),
            ..ImageHrefResolver::default()
        },
        font: &fonts,
    };
    let drawing = Tree::from_data(svg, &options, &resolvers).map_err(|error| error.to_string())?;
    let mut picture = Pixmap::new(SIDE_IN_PIXELS, SIDE_IN_PIXELS).ok_or("no room for it")?;
    let side = SIDE_IN_PIXELS as f32;
    let (width, height) = (drawing.size().width(), drawing.size().height());
    let scale = side / width.max(height);
    let centred = Transform::from_scale(scale, scale)
        .post_translate((side - width * scale) / 2.0, (side - height * scale) / 2.0);
    resvg::render(&drawing, centred, &mut picture.as_mut());
    picture.encode_png().map_err(|error| error.to_string())
}

fn android_fonts() -> fontdb::Database {
    let mut fonts = fontdb::Database::new();
    fonts.load_fonts_dir("/system/fonts");
    fonts.set_sans_serif_family("Roboto");
    fonts.set_serif_family("Noto Serif");
    fonts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn(svg: &str) -> Pixmap {
        Pixmap::decode_png(&draw_as_png(svg.as_bytes()).unwrap()).unwrap()
    }

    fn color_at(picture: &Pixmap, x: u32, y: u32) -> [u8; 4] {
        let color = picture.pixel(x, y).unwrap().demultiply();
        [color.red(), color.green(), color.blue(), color.alpha()]
    }

    #[test]
    fn it_fills_the_picture_whatever_its_own_size() {
        let picture = drawn(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><rect width="8" height="8" fill="#2f6f5e"/></svg>"##,
        );
        for (x, y) in [(0, 0), (96, 96), (191, 191)] {
            assert_eq!(color_at(&picture, x, y), [0x2f, 0x6f, 0x5e, 255]);
        }
    }

    #[test]
    fn a_wide_one_is_centred() {
        let picture = drawn(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 4"><rect width="8" height="4" fill="#ff0000"/></svg>"##,
        );
        assert_eq!(color_at(&picture, 96, 96), [255, 0, 0, 255]);
        assert_eq!(color_at(&picture, 96, 10), [0, 0, 0, 0]);
        assert_eq!(color_at(&picture, 96, 181), [0, 0, 0, 0]);
    }

    #[test]
    fn it_shows_no_file_of_the_phone() {
        let secret = std::env::temp_dir().join(format!("{}.png", uuid::Uuid::new_v4()));
        let mut red = Pixmap::new(4, 4).unwrap();
        red.fill(resvg::tiny_skia::Color::from_rgba8(255, 0, 0, 255));
        red.save_png(&secret).unwrap();
        let picture = drawn(&format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 4 4"><image href="{}" width="4" height="4"/></svg>"#,
            secret.display()
        ));
        std::fs::remove_file(&secret).unwrap();
        assert_eq!(color_at(&picture, 96, 96), [0, 0, 0, 0]);
    }

    #[test]
    fn what_is_no_drawing_is_an_error() {
        assert!(draw_as_png(b"<svg").is_err());
    }
}
