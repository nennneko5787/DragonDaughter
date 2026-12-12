use std::path::Path;

use crate::model::Document;

pub fn encode(doc: &Document) -> Result<Vec<u8>, String> {
    serde_json::to_vec_pretty(doc).map_err(|error| format!("保存データを作れません: {error}"))
}

pub fn decode(bytes: &[u8]) -> Result<Document, String> {
    let doc: Document = serde_json::from_slice(bytes)
        .map_err(|error| format!("プロジェクトを解析できません: {error}"))?;
    if !doc.width.is_finite()
        || !doc.height.is_finite()
        || doc.width < 1.0
        || doc.height < 1.0
        || doc.width > 100_000.0
        || doc.height > 100_000.0
    {
        return Err("キャンバスサイズが不正です".to_owned());
    }
    Ok(doc)
}

pub fn save(doc: &Document, path: &Path) -> Result<(), String> {
    let json = encode(doc)?;

    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
        && !parent.is_dir()
    {
        return Err(format!(
            "保存先のフォルダがありません: {}",
            parent.display()
        ));
    }

    let temp = path.with_extension("0vk.tmp");
    std::fs::write(&temp, json).map_err(|error| format!("ファイルを書き込めません: {error}"))?;
    std::fs::rename(&temp, path).map_err(|error| format!("ファイルを保存できません: {error}"))
}

pub fn load(path: &Path) -> Result<Document, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("ファイルを読めません: {error}"))?;
    decode(&bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Effect, Element, GroupShape, Object, Paint, RectShape, Rgba, Transform};

    #[test]
    fn saves_and_loads_project() {
        let mut doc = Document::blank();
        doc.width = 640.0;
        doc.height = 480.0;
        doc.background = Some(Rgba::new(255, 255, 255, 255));
        doc.objects.push(Object {
            name: "rect".to_owned(),
            visible: true,
            locked: false,
            opacity: 0.75,
            effects: Vec::new(),
            element: Element::Rect(RectShape {
                x: 10.0,
                y: 20.0,
                w: 100.0,
                h: 50.0,
                radius: 8.0,
                paint: Paint::filled(Rgba::new(255, 0, 0, 255)),
                transform: Transform {
                    rotation: 30.0,
                    skew_x: 10.0,
                    ..Transform::default()
                },
            }),
        });
        doc.objects[0].effects.push(Effect::drop_shadow());
        doc.objects[0].effects.push(Effect::monochrome());
        doc.objects.push(Object {
            name: "group".to_owned(),
            visible: true,
            locked: false,
            opacity: 0.5,
            effects: Vec::new(),
            element: Element::Group(GroupShape {
                children: vec![Object {
                    name: "child".to_owned(),
                    visible: true,
                    locked: false,
                    opacity: 1.0,
                    effects: Vec::new(),
                    element: Element::Rect(RectShape {
                        x: 300.0,
                        y: 200.0,
                        w: 80.0,
                        h: 40.0,
                        radius: 4.0,
                        paint: Paint::filled(Rgba::new(0, 120, 255, 255)),
                        transform: Transform {
                            rotation: -15.0,
                            ..Transform::default()
                        },
                    }),
                }],
                transform: Transform {
                    rotation: 20.0,
                    flip_x: true,
                    ..Transform::default()
                },
            }),
        });

        std::fs::create_dir_all("target/test-output").unwrap();
        let path = std::path::PathBuf::from("target/test-output/roundtrip.0vk");
        save(&doc, &path).expect("save");
        let loaded = load(&path).expect("load");
        assert_eq!(loaded, doc);
    }

    #[test]
    fn sample_project_loads() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("samples/logo.0vk");
        let doc = load(&path).expect("load sample project");
        assert_eq!(doc.objects.len(), 2);
        let Element::Group(group) = &doc.objects[1].element else {
            panic!("expected sample group");
        };
        assert_eq!(group.children.len(), 2);
        assert_eq!(group.children[0].name, "スター");
        assert_eq!(group.children[1].name, "ロゴタイプ");
    }

    #[test]
    fn loads_legacy_layer_format() {
        let dir = std::path::PathBuf::from("target/test-output/legacy");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("legacy.0vk");
        let legacy = r#"{
          "width": 100.0,
          "height": 100.0,
          "background": null,
          "layers": [
            {
              "name": "old group",
              "visible": true,
              "locked": false,
              "opacity": 1.0,
              "element": {
                "Group": {
                  "children": [
                    {
                      "Rect": {
                        "x": 1.0,
                        "y": 2.0,
                        "w": 3.0,
                        "h": 4.0,
                        "radius": 0.0,
                        "paint": { "fill": null, "stroke": null },
                        "transform": {
                          "rotation": 0.0,
                          "skew_x": 0.0,
                          "skew_y": 0.0,
                          "flip_x": false,
                          "flip_y": false
                        }
                      }
                    }
                  ],
                  "transform": {
                    "rotation": 0.0,
                    "skew_x": 0.0,
                    "skew_y": 0.0,
                    "flip_x": false,
                    "flip_y": false
                  }
                }
              }
            }
          ]
        }"#;
        std::fs::write(&path, legacy).unwrap();
        let loaded = load(&path).expect("load legacy project");
        assert_eq!(loaded.objects.len(), 1);
        let Element::Group(group) = &loaded.objects[0].element else {
            panic!("expected group");
        };
        assert_eq!(group.children.len(), 1);
        assert_eq!(group.children[0].name, "四角形");
        assert!(group.children[0].visible);
        assert_eq!(group.children[0].opacity, 1.0);
    }

    #[test]
    fn saves_and_loads_embedded_image() {
        use image::ImageEncoder as _;

        let pixels: Vec<u8> = std::iter::repeat_n([0u8, 128, 255, 255], 32 * 32)
            .flatten()
            .collect();
        let mut png = Vec::new();
        image::codecs::png::PngEncoder::new(&mut png)
            .write_image(&pixels, 32, 32, image::ExtendedColorType::Rgba8)
            .expect("encode png");

        let object = crate::import::import_image(&png, "image.png", 256.0, 256.0).expect("image");
        let original_png = match &object.element {
            Element::Image(image) => image.data.png.clone(),
            _ => unreachable!(),
        };

        let mut doc = Document::blank();
        doc.width = 256.0;
        doc.height = 256.0;
        doc.objects.push(object);

        std::fs::create_dir_all("target/test-output").unwrap();
        let path = std::path::PathBuf::from("target/test-output/image.0vk");
        save(&doc, &path).expect("save");
        let loaded = load(&path).expect("load");

        let loaded_png = match &loaded.objects[0].element {
            Element::Image(image) => image.data.png.clone(),
            _ => panic!("expected image"),
        };
        assert_eq!(loaded_png, original_png);

        let mut engine = crate::text::TextEngine::new();
        let pixmap = crate::render::render_document(&loaded, 1.0, &mut engine);
        let blue = pixmap
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|px| px[2] > 200 && px[3] > 0)
            .count();
        assert!(blue > 100);
    }
}
