---
name: slint-rust-graphics
description: Графика Slint в Rust: Image и SharedPixelBuffer, Color и именованные цвета, Brush и градиенты, PathData, BorderRadius, шрифты fontique — читать при работе с картинками/цветами/градиентами/путями.
metadata:
  type: reference
---

# Slint Rust: графика (image, color, brush, path, border_radius, fonts)

**Что здесь.** Конспект графического API Slint 1.20 (master, commit `c841fb4`) из `internal/core/graphics/` и `internal/core/font_collection.rs`: все способы создать `Image`, пиксельные буферы, `Color` с именованными цветами, `Brush` и три вида градиентов, `PathData`/`PathElement`, `BorderRadius`, шрифтовые коллекции fontique.

**Когда читать.** Пишешь Rust-код для «spider»: загрузка/отрисовка аватарок и вложений, программная генерация картинок, цвета и градиенты UI, SVG-пути, кастомные шрифты.

Все типы (`Image`, `LoadImageError`, `SharedPixelBuffer<Rgba8Pixel>`, `SharedString`, `SharedVector`, `StyledText`, `Brush`, `Color`, `Keys`) — `Send + Sync` (статические проверки в `api/rs/slint/lib.rs`): можно строить в рабочих потоках и пересылать в event loop. Клоны `Image`, `Brush`, `SharedPixelBuffer` делят одни данные — клонирование дешёвое. Публичный Rust-API живёт в crate `slint` (реэкспорт из `i_slint_core::graphics`); типы `#[doc(hidden)]` — внутренние.

## Image

`pub struct Image` (`#[repr(transparent)]` над `ImageInner`; `Default + Clone + Debug + PartialEq + From<ImageInner>`). Клоны делят данные. Пример из doc-комментария — рендер своим кодом в буфер и импорт:

```rust
use slint::{SharedPixelBuffer, Rgb8Pixel, Image};

fn low_level_render(width: u32, height: u32, buffer: &mut [u8]) {
    // render beautiful circle or other shapes here
}

let mut pixel_buffer = SharedPixelBuffer::<Rgb8Pixel>::new(320, 200);
low_level_render(pixel_buffer.width(), pixel_buffer.height(), pixel_buffer.make_mut_bytes());
let image = Image::from_rgb8(pixel_buffer);
```

### Способы создать Image

| Метод | Сигнатура | Features / примечания |
|---|---|---|
| `Image::load_from_path` | `(path: &std::path::Path) -> Result<Self, LoadImageError>` | `image-decoders` (или web+`std`). Форматы: SVG, PNG, JPEG; `image-default-formats` добавляет AVIF, BMP, DDS, Farbfeld, GIF, HDR, ICO, EXR, PNM, QOI, TGA, TIFF, WebP. На web всегда ошибка |
| `Image::from_rgb8` | `(buffer: SharedPixelBuffer<Rgb8Pixel>) -> Self` | без alpha |
| `Image::from_rgba8` | `(buffer: SharedPixelBuffer<Rgba8Pixel>) -> Self` | |
| `Image::from_rgba8_premultiplied` | `(buffer: SharedPixelBuffer<Rgba8Pixel>) -> Self` | alpha уже умножена на RGB — эффективнее для рендера |
| `Image::from_rgb565` | `(buffer: SharedPixelBuffer<Rgb565Pixel>) -> Self` | (image-pixel-format-rgb565) |
| `Image::from_gray8` | `(buffer: SharedPixelBuffer<Gray8Pixel>) -> Self` | (image-pixel-format-gray8) |
| `Image::load_from_svg_data` | `(buffer: &[u8]) -> Result<Self, LoadImageError>` | (svg; на web без decoders — браузер рендерит; svgz на web не поддерживается) |
| `Image::load_from_data` | `(data: &[u8], format: Option<&str>) -> Result<Self, LoadImageError>` | `image-decoders`/web. `format` — нижний регистр расширения (`"png"`, `"jpg"`, `"svg"`); `None` — угадать по данным (SVG узнаётся только если данные начинаются с `<?xml` или `<svg`) |
| `Image::from_borrowed_gl_2d_rgba_texture` | `unsafe (texture_id: NonZeroU32, size: IntSize) -> Self` | **deprecated since 1.2.0** — используйте `BorrowedOpenGLTextureBuilder`; не wasm |

Примечание о фичах: `image-decoders`, `svg`, `image-pixel-format-rgb565/gray8`, `unstable-wgpu-29/30` в колонке «Features» — это `cfg`-фичи внутреннего крейта `i-slint-core` (бэкенды и рендереры включают нужные сами). В `Cargo.toml` приложения выставляются только публичные фичи крейта `slint` (полный список — [slint-rust-api](slint-rust-api.md)): `image-default-formats` (доп. форматы; без неё — только PNG и JPEG), `image-pixel-format-rgb565`, `image-pixel-format-gray8`, `unstable-wgpu-29`, `unstable-wgpu-30`.

Импорт готовых пикселей из crate `image` (пример из doc):

```rust
use slint::{SharedPixelBuffer, Rgba8Pixel, Image};
let mut cat_image = image::open("cat.png").expect("Error loading cat image").into_rgba8();
image::imageops::colorops::brighten_in_place(&mut cat_image, 20);
let buffer = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
    cat_image.as_raw(), cat_image.width(), cat_image.height());
let image = Image::from_rgba8(buffer);
```

### Методы Image

- `size(&self) -> IntSize` — размер в пикселях.
- `path(&self) -> Option<&std::path::Path>` (std) — путь, если создан через `load_from_path`.
- `to_rgb8(&self) -> Option<SharedPixelBuffer<Rgb8Pixel>>` — `None` для borrowed OpenGL-текстур; у анимаций первый кадр; RGBA8 не конвертируется в RGB8 (потеря alpha), RGB565/Gray8 конвертируются.
- `to_rgba8(&self) -> Option<SharedPixelBuffer<Rgba8Pixel>>`.
- `to_rgba8_premultiplied(&self) -> Option<SharedPixelBuffer<Rgba8Pixel>>`.
- `set_nine_slice_edges(&mut self, top: u16, right: u16, bottom: u16, left: u16)` — nine-slice scaling; нули во всех четырёх убирают nine-slice.
- `to_wgpu_29_texture(&self) -> Option<wgpu_29::Texture>` (unstable-wgpu-29) и `to_wgpu_30_texture(&self) -> Option<wgpu_30::Texture>` (unstable-wgpu-30) — нестабильные, могут меняться между минорными релизами.

### LoadImageError

`pub struct LoadImageError(());` — `Default + Debug + PartialEq`, `Display` пишет `"The image cannot be loaded"`, `std::error::Error` при `std`. Единственная ошибка загрузки: `load_from_path`/`load_from_data`/`load_from_svg_data` возвращают её при любой неудаче (детали — в debug-лог Slint).

### Загрузка и кэширование (ImageCacheKey, ImageInner)

Кэш декодированных картинок (`internal/core/graphics/image/cache.rs`) индексируется `ImageCacheKey`:

| Вариант | Значение | Ключ |
|---|---|---|
| `Invalid = 0` | нет ключа (программно созданные картинки, WGPU-текстуры) | — |
| `Path(CachedPath) = 1` | путь на диске + время изменения (`CachedPath { path: SharedString, last_modified: u32 }`) | (std/ffi) |
| `URL(SharedString) = 2` | URL (только wasm) | |
| `EmbeddedData(usize) = 3` | адрес статических встроенных данных | `ImageCacheKey::from_embedded_image_data(data: &'static [u8])` |

`ImageInner` (внутреннее представление, `#[non_exhaustive]`): `None`, `EmbeddedImage { cache_key, buffer: SharedImageBuffer }`, `Svg(VRc<ParsedSVG>)` (svg), `HTMLImage` (wasm), `BorrowedOpenGLTexture(BorrowedOpenGLTexture)`, `NineSlice(VRc<NineSliceImage>)`, `WGPUTexture` (unstable-wgpu-29/30), `AnimatedImage(VRc<AnimatedImage>)`, `OwnedTextures(Arc<StaticTextures<OwnedStorage>>)` (owned-pre-rendered-resources), `StaticTextures(&'static StaticTextures<StaticStorage>)`. `AnimatedImage` (image-decoders) — картинка с несколькими кадрами (GIF и т.п.); `first_frame(&self) -> Image`.

### BorrowedOpenGLTexture (не wasm) и WGPUTexture

`BorrowedOpenGLTexture { texture_id: NonZeroU32, size: IntSize, origin: BorrowedOpenGLTextureOrigin }` — `#[non_exhaustive]`; владение текстурой остаётся у приложения. Builder:

```rust
use slint::graphics::{BorrowedOpenGLTextureBuilder, BorrowedOpenGLTextureOrigin};
let builder = unsafe { BorrowedOpenGLTextureBuilder::new_gl_2d_rgba_texture(texture_id, size) }
    .origin(BorrowedOpenGLTextureOrigin::TopLeft);
let image: slint::Image = builder.build();
```

- `unsafe new_gl_2d_rgba_texture(texture_id: NonZeroU32, size: IntSize) -> Self` — текстура должна быть `GL_TEXTURE_2D` с `GL_RGBA`, из того же контекста, что в `Window::set_rendering_notifier`; между окнами не шарить.
- `new_webgl_2d_rgba_texture(texture: web_sys::WebGlTexture, size: IntSize) -> Self` (wasm).
- `.origin(BorrowedOpenGLTextureOrigin) -> Self` — `TopLeft` (по умолчанию) | `BottomLeft` (переворот по вертикали).
- `WGPUTexture` (unstable-wgpu-29/30) — enum `WGPU29Texture(wgpu_29::Texture)` / `WGPU30Texture(wgpu_30::Texture)`; вне web `Send + Sync`; в кэше не участвует (`ImageCacheKey::Invalid`).

### Внутренние функции рендера (i_slint_core, не реэкспортируются в slint)

`fit(...) -> Option<FitResult>` (расчёт вписывания по `ImageFit`/alignment/tiling), `fit9slice(source_rect: IntSize, [t,r,b,l]: [u16;4], ...) -> impl Iterator<Item = FitResult>`, `FitResult { clip_rect: IntRect, source_to_target_x: f32, source_to_target_y: f32, size, offset, tiled: Option<Point2D<u32>> }`, `image_to_rgba8_with_target_size(image: &Image, target_size: IntSize)` — SVG растеризуется под целевой размер; `scalable_render_size`, `aspect_preserving_render_size`, `transformed_scalable_render_size` (масштаб transform округляется вверх до степени двойки, максимум 2048px), `transform_max_scale`, `svg_needs_rasterizing_again`, `image_mime_type_from_extension`.

Источник: `internal/core/graphics/image.rs`
rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

## SharedPixelBuffer и типы пикселей

`pub struct SharedPixelBuffer<Pixel>` — референс-каунтед контейнер пикселей (`repr(C)`, `Clone + Debug`):

- `new(width: u32, height: u32) -> Self` (Pixel: `Clone + Default`) — пиксели = `Default::default()`.
- `clone_from_slice<SourcePixelType>(pixel_slice: &[SourcePixelType], width: u32, height: u32) -> Self` (Pixel: `Clone`; `[SourcePixelType]: rgb::AsPixels<Pixel>`) — конвертация из чужого буфера; паникует, если срез не ровно `width * height` пикселей (4 байта/пиксель для `Rgba8Pixel`, 3 для `Rgb8Pixel`, 1 для `Gray8Pixel`).
- `width() -> u32`, `height() -> u32`, `size() -> IntSize`.
- `as_slice(&self) -> &[Pixel]`; `make_mut_slice(&mut self) -> &mut [Pixel]` (копирует при шаринге).
- `as_bytes(&self) -> &[u8]`, `make_mut_bytes(&mut self) -> &mut [u8]` (Pixel: `rgb::Pod`).

Типы пикселей:

| Тип | Определение |
|---|---|
| `Rgb8Pixel` | alias `rgb::RGB8` — r/g/b по u8 |
| `Rgba8Pixel` | alias `rgb::RGBA8` — r/g/b/a по u8 |
| `Gray8Pixel` | `pub struct Gray8Pixel(pub u8)` — яркость 0..255 |
| `Rgb565Pixel` | `pub struct Rgb565Pixel(pub u16)` — 5R/6G/5B; `from_rgb(r,g,b)`, `red()/green()/blue() -> u8` (масштабируются до 255) |

Конверсии: `Gray8Pixel -> Rgb8Pixel/Rgba8Pixel`, `Rgb565Pixel <-> Rgb8Pixel`, `Rgb565Pixel -> Rgba8Pixel`, `Color -> Rgb8Pixel/Rgba8Pixel`.

`pub enum SharedImageBuffer` (`#[non_exhaustive]`, `Clone`): `RGB8(SharedPixelBuffer<Rgb8Pixel>)`, `RGBA8(SharedPixelBuffer<Rgba8Pixel>)`, `RGBA8Premultiplied(SharedPixelBuffer<Rgba8Pixel>)`, `RGB565(...)` (image-pixel-format-rgb565), `Gray8(...)` (image-pixel-format-gray8). Методы `width/height/size`; `PartialEq` сравнивает указатели данных (sharing), не содержимое. Декодер отдаёт `RGBA8Premultiplied` для картинок с alpha и `RGB8` без.

Источник: `internal/core/graphics/image.rs`
rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

## Color

`pub struct Color { red, green, blue, alpha: Channel }`, где `Channel = u8` (по умолчанию) или `f32` (feature (32-bit-color)). `Copy + Clone + PartialEq + PartialOrd + Debug + Default`, serde по feature (serde). Интерполируется в анимациях (`InterpolatedPropertyValue`, через `mix`).

```rust
use slint::{Color, RgbaColor};
let col = some_color.to_argb_f32();
do_something_with_red_and_green(col.red, col.green);
let RgbaColor { red, blue, green, .. } = some_color.to_argb_u8();
do_something_with_red(red);
let new_col = Color::from(RgbaColor { red: 0.5, green: 0.65, blue: 0.32, alpha: 1. });
```

### Конструкторы и конвертации Color

| Метод | Сигнатура | Примечание |
|---|---|---|
| `from_argb_encoded` | `const (encoded: u32) -> Color` | `0xAARRGGBB` |
| `as_argb_encoded` | `(&self) -> u32` | обратно `0xAARRGGBB` |
| `from_argb_u8` | `const (alpha: u8, red: u8, green: u8, blue: u8) -> Self` | |
| `from_rgb_u8` | `const (red: u8, green: u8, blue: u8) -> Self` | alpha = 255 |
| `from_argb_f32` | `(alpha: f32, red: f32, green: f32, blue: f32) -> Self` | каналы 0..1 |
| `from_rgb_f32` | `(red: f32, green: f32, blue: f32) -> Self` | alpha = 1.0 |
| `to_argb_u8` | `(&self) -> RgbaColor<u8>` | деструктурирование |
| `to_argb_f32` | `(&self) -> RgbaColor<f32>` | |
| `from_hsva` | `(hue: f32, saturation: f32, value: f32, alpha: f32) -> Self` | hue 0..360, остальное 0..1 |
| `to_hsva` | `(&self) -> HsvaColor` | |
| `from_oklch` | `(lightness: f32, chroma: f32, hue: f32, alpha: f32) -> Self` | L 0..1, chroma ~0..0.4, hue 0..360 |
| `to_oklch` | `(&self) -> OklchColor` | |
| `red` / `green` / `blue` / `alpha` | `(&self) -> u8` | канал 0..255 |

### Модификации Color (все `#[must_use]`)

- `brighter(&self, factor: f32) -> Self` — HSV value *= (1+factor); `brighter(0.2)` = +20% яркости.
- `darker(&self, factor: f32) -> Self` — value /= (1+factor).
- `transparentize(&self, factor: f32) -> Self` — alpha *= (1-factor); отрицательный factor повышает непрозрачность:

```rust
let red = Color::from_argb_f32(1.0, 1.0, 0.0, 0.0);
assert_eq!(red.transparentize(0.5), Color::from_argb_f32(0.5, 1.0, 0.0, 0.0));
```

- `mix(&self, other: &Self, factor: f32) -> Self` — микс по алгоритму Sass (учитывает alpha):

```rust
let red = Color::from_rgb_f32(1.0, 0.0, 0.0);
let black = Color::from_rgb_f32(0.0, 0.0, 0.0);
assert_eq!(red.mix(&black, 0.5), Color::from_rgb_f32(0.5, 0.0, 0.0));
```

- `with_alpha(&self, alpha: f32) -> Self` — задать alpha (0..1, clamp).
- `Display` печатает `argb(a, r, g, b)`.

### Вспомогательные структуры

- `RgbaColor<T> { alpha: T, red: T, green: T, blue: T }` — `T = u8` (0..255) или `f32` (0..1); конверсии `RgbaColor<u8> <-> RgbaColor<f32> <-> Color`. `RgbaColorU8` — alias для макросов (`#[doc(hidden)]`).
- `HsvaColor { hue: f32, saturation: f32, value: f32, alpha: f32 }` — hue в градусах 0..360, остальные 0..1.
- `OklchColor { lightness: f32, chroma: f32, hue: f32, alpha: f32 }` — Oklch: перцептуально равномерное пространство (https://bottosson.github.io/posts/oklab/).

### Именованные цвета

В `.slint` доступны имена цветов CSS (https://drafts.csswg.org/css-color/#named-colors) плюс `transparent`; таблица — `named_colors()` в `internal/common/color_parsing.rs` (в Rust-API констант `Color::red` и т.п. нет — используйте `Color::from_argb_encoded(0xFFRRGGBB)` или `Color::from_rgb_u8(r, g, b)`). Литералы `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa` парсит `parse_color_literal(str: &str) -> Option<u32>` (возвращает `0xaarrggbb`).

| Имя | HEX | Имя | HEX | Имя | HEX | Имя | HEX |
|---|---|---|---|---|---|---|---|
| aliceblue | #F0F8FF | antiquewhite | #FAEBD7 | aqua | #00FFFF | aquamarine | #7FFFD4 |
| azure | #F0FFFF | beige | #F5F5DC | bisque | #FFE4C4 | black | #000000 |
| blanchedalmond | #FFEBCD | blue | #0000FF | blueviolet | #8A2BE2 | brown | #A52A2A |
| burlywood | #DEB887 | cadetblue | #5F9EA0 | chartreuse | #7FFF00 | chocolate | #D2691E |
| coral | #FF7F50 | cornflowerblue | #6495ED | cornsilk | #FFF8DC | crimson | #DC143C |
| cyan | #00FFFF | darkblue | #00008B | darkcyan | #008B8B | darkgoldenrod | #B8860B |
| darkgray | #A9A9A9 | darkgreen | #006400 | darkgrey | #A9A9A9 | darkkhaki | #BDB76B |
| darkmagenta | #8B008B | darkolivegreen | #556B2F | darkorange | #FF8C00 | darkorchid | #9932CC |
| darkred | #8B0000 | darksalmon | #E9967A | darkseagreen | #8FBC8F | darkslateblue | #483D8B |
| darkslategray | #2F4F4F | darkslategrey | #2F4F4F | darkturquoise | #00CED1 | darkviolet | #9400D3 |
| deeppink | #FF1493 | deepskyblue | #00BFFF | dimgray | #696969 | dimgrey | #696969 |
| dodgerblue | #1E90FF | firebrick | #B22222 | floralwhite | #FFFAF0 | forestgreen | #228B22 |
| fuchsia | #FF00FF | gainsboro | #DCDCDC | ghostwhite | #F8F8FF | gold | #FFD700 |
| goldenrod | #DAA520 | gray | #808080 | green | #008000 | greenyellow | #ADFF2F |
| grey | #808080 | honeydew | #F0FFF0 | hotpink | #FF69B4 | indianred | #CD5C5C |
| indigo | #4B0082 | ivory | #FFFFF0 | khaki | #F0E68C | lavender | #E6E6FA |
| lavenderblush | #FFF0F5 | lawngreen | #7CFC00 | lemonchiffon | #FFFACD | lightblue | #ADD8E6 |
| lightcoral | #F08080 | lightcyan | #E0FFFF | lightgoldenrodyellow | #FAFAD2 | lightgray | #D3D3D3 |
| lightgreen | #90EE90 | lightgrey | #D3D3D3 | lightpink | #FFB6C1 | lightsalmon | #FFA07A |
| lightseagreen | #20B2AA | lightskyblue | #87CEFA | lightslategray | #778899 | lightslategrey | #778899 |
| lightsteelblue | #B0C4DE | lightyellow | #FFFFE0 | lime | #00FF00 | limegreen | #32CD32 |
| linen | #FAF0E6 | magenta | #FF00FF | maroon | #800000 | mediumaquamarine | #66CDAA |
| mediumblue | #0000CD | mediumorchid | #BA55D3 | mediumpurple | #9370DB | mediumseagreen | #3CB371 |
| mediumslateblue | #7B68EE | mediumspringgreen | #00FA9A | mediumturquoise | #48D1CC | mediumvioletred | #C71585 |
| midnightblue | #191970 | mintcream | #F5FFFA | mistyrose | #FFE4E1 | moccasin | #FFE4B5 |
| navajowhite | #FFDEAD | navy | #000080 | oldlace | #FDF5E6 | olive | #808000 |
| olivedrab | #6B8E23 | orange | #FFA500 | orangered | #FF4500 | orchid | #DA70D6 |
| palegoldenrod | #EEE8AA | palegreen | #98FB98 | paleturquoise | #AFEEEE | palevioletred | #DB7093 |
| papayawhip | #FFEFD5 | peachpuff | #FFDAB9 | peru | #CD853F | pink | #FFC0CB |
| plum | #DDA0DD | powderblue | #B0E0E6 | purple | #800080 | rebeccapurple | #663399 |
| red | #FF0000 | rosybrown | #BC8F8F | royalblue | #4169E1 | saddlebrown | #8B4513 |
| salmon | #FA8072 | sandybrown | #F4A460 | seagreen | #2E8B57 | seashell | #FFF5EE |
| sienna | #A0522D | silver | #C0C0C0 | skyblue | #87CEEB | slateblue | #6A5ACD |
| slategray | #708090 | slategrey | #708090 | snow | #FFFAFA | springgreen | #00FF7F |
| steelblue | #4682B4 | tan | #D2B48C | teal | #008080 | thistle | #D8BFD8 |
| tomato | #FF6347 | transparent | #00000000 | turquoise | #40E0D0 | violet | #EE82EE |
| wheat | #F5DEB3 | white | #FFFFFF | whitesmoke | #F5F5F5 | yellow | #FFFF00 |
| yellowgreen | #9ACD32 | | | | | | |

Источник: `internal/core/graphics/color.rs`, `internal/common/color_parsing.rs`
rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

## Brush и градиенты

`pub enum Brush` (`#[non_exhaustive]`, `Clone + PartialEq + Debug`, `From<Color>`; клонирование дешёвое):

| Вариант | Содержимое | Описание |
|---|---|---|
| `SolidColor(Color)` | сплошной цвет | |
| `LinearGradient(LinearGradientBrush)` | стопы вдоль линии под углом | |
| `RadialGradient(RadialGradientBrush)` | круговой/эллиптический градиент | центр по умолчанию — середина bbox |
| `ConicGradient(ConicGradientBrush)` | градиент, вращающийся вокруг центра | |

`Default` = `SolidColor(Color::default())` (прозрачный).

### Методы Brush

- `color(&self) -> Color` — цвет для SolidColor; для градиентов — цвет первого стопа.
- `is_transparent(&self) -> bool` — true только для SolidColor с alpha == 0 (градиенты — false).
- `is_opaque(&self) -> bool` — true, если все стопы (или цвет) имеют alpha == 255; градиент без стопов — не opaque.
- `brighter(&self, factor: f32) -> Self`, `darker(&self, factor: f32) -> Self`, `transparentize(&self, amount: f32) -> Self`, `with_alpha(&self, alpha: f32) -> Self` — все `#[must_use]`; применяют соответствующий метод `Color` ко всем цветам (angle/color_space градиентов сохраняются).

```rust
use slint::graphics::*;
assert!(Brush::default().is_transparent());
assert!(Brush::SolidColor(Color::from_argb_u8(0, 255, 128, 140)).is_transparent());
assert!(Brush::SolidColor(Color::from_rgb_u8(128, 140, 210)).is_opaque());
assert!(!Brush::LinearGradient(LinearGradientBrush::new(0., [])).is_opaque());
```

### GradientStop и GradientColorSpace

`pub struct GradientStop { pub color: Color, pub position: f32 }` — position нормализована 0..1 по всей фигуре.

`GradientColorSpace` (`#[doc(hidden)]` реэкспорт из `i_slint_common`; `Copy + Default`; `Display`/`FromStr` — CSS-имена): `Srgb` (по умолчанию) | `Oklch` | `Oklab` | `Hsl` — пространство интерполяции стопов (CSS-клауза `in <space>`).

Внутри градиенты хранят «фиктивные» стопы-заголовки перед реальными: `LINEAR_GRADIENT_HEADER = 2` (angle, color space), `RADIAL_GRADIENT_HEADER = 6` (center x/y, radius x/y, shape, color space), `CONIC_GRADIENT_HEADER = 4` (angle, center x/y, color space) — все три константы `#[doc(hidden)] pub const ... : usize`.

### LinearGradientBrush

`pub struct LinearGradientBrush(SharedVector<GradientStop>)` (`Clone + PartialEq + Debug`):

- `new(angle: f32, stops: impl IntoIterator<Item = GradientStop>) -> Self` — angle в градусах; стопы сами сортируются.
- `with_color_space(self, color_space: GradientColorSpace) -> Self` (`#[doc(hidden)]`), `color_space(&self) -> GradientColorSpace` (`#[doc(hidden)]`).
- `angle(&self) -> f32`; `stops(&self) -> impl Iterator<Item = &GradientStop>` — отсортированы по position.

### RadialGradientBrush

`pub struct RadialGradientBrush(SharedVector<GradientStop>)` (`Clone + Debug`; `PartialEq` — NaN-центры равны). По умолчанию CSS `farthest-corner` (проходит через дальний угол bbox; у эллипса соотношение сторон — по расстояниям до дальних сторон).

- `new_circle(stops: impl IntoIterator<Item = GradientStop>) -> Self`, `new_ellipse(stops) -> Self` — центр в середине bbox.
- `with_center(self, cx: f32, cy: f32) -> Self` — центр в локальных логических координатах.
- `with_radius(self, r: f32) -> Self` — круг с радиусом (отрицательные → 0).
- `with_radii(self, rx: f32, ry: f32) -> Self` — эллипс с двумя радиусами.
- `is_circle(&self) -> bool`; `explicit_center()/explicit_radii() -> Option<(f32, f32)>` (`#[doc(hidden)]`).
- `center_or_default(&self, width: f32, height: f32) -> (f32, f32)`; `radii_or_default(&self, width, height) -> (f32, f32)` — с фолбэком на bbox/default; варианты `_scaled(..., scale_factor: f32)` для целевого координатного пространства.
- `radius_or_default` / `radius_or_default_scaled` — **deprecated since 1.19.0**, используйте `radii_or_default`/`radii_or_default_scaled`.
- Константы: `RADIAL_GRADIENT_DEFAULT_RADIUS: f32 = -1.0` (default farthest-corner), `RADIAL_GRADIENT_SHAPE_CIRCLE: f32 = 0.0`, `RADIAL_GRADIENT_SHAPE_ELLIPSE: f32 = 1.0`.

### ConicGradientBrush

`pub struct ConicGradientBrush(SharedVector<GradientStop>)` (`Clone + Debug`; `PartialEq` — NaN-центры равны):

- `new(angle: f32, stops: impl IntoIterator<Item = GradientStop>) -> Self` — angle в градусах (CSS `from <angle>`); стопы нормализуются в [0,1] с граничными стопами и поворачиваются на angle внутри `new`.
- `new_with_color_space(angle, color_space, stops)` (`#[doc(hidden)]`); `color_space()` (`#[doc(hidden)]`).
- `stops(&self) -> impl Iterator<Item = &GradientStop>` — уже повёрнутые согласно from_angle.
- `with_center(self, cx: f32, cy: f32) -> Self`; `center_or_default(&self, width, height) -> (f32, f32)`; `center_or_default_scaled(&self, width, height, scale_factor) -> (f32, f32)`.

### Внутренний resolve-слой (i_slint_core)

`resolve_brush<'a>(...) -> Option<ResolvedBrush<'a>>` переводит `Brush` в физические пиксели с каноническими стопами (общая интерпретация для всех рендереров); варианты `ResolvedBrush::Color/LinearGradient/RadialGradient/ConicGradient` со структурами `ResolvedLinearGradient { start, end, color_space, stops }`, `ResolvedRadialGradient { center, radius_x, radius_y, color_space, stops }`, `ResolvedConicGradient { center, color_space, stops }`. В публичный `slint::` crate не реэкспортируется — прикладному коду не нужен.

Источник: `internal/core/graphics/brush.rs`, `internal/common/gradient_color_space.rs`
rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

## PathData и PathElement

`pub enum PathData` (`Clone + Debug + PartialEq + Default`, `#[repr(C, u8)]`) — путь в одном из представлений:

| Вариант | Данные | Описание |
|---|---|---|
| `None` | — | пустой путь (default) |
| `Elements(SharedVector<PathElement>)` | высокоуровневые элементы | |
| `Events(SharedVector<PathEvent>, SharedVector<lyon_path::math::Point>)` | низкоуровневые события + координаты | |
| `Commands(SharedString)` | SVG-строка команд (`"M 0 0 L 10 0 ..."`) | парсится lyon_extra; ошибки — в debug_log |

`PathData::iter(self) -> Option<PathDataIterator>` — итерация в терминах lyon-событий `lyon_path::Event<Point, Point>`.

`pub enum PathElement` (`#[repr(C, u8)]`, `Clone + Debug + PartialEq`, `From`):

| Вариант | Структура | Поля |
|---|---|---|
| `MoveTo(PathMoveTo)` | `PathMoveTo { x: f32, y: f32 }` | новая текущая позиция; неявно закрывает предыдущий подпуть |
| `LineTo(PathLineTo)` | `PathLineTo { x: f32, y: f32 }` | прямая линия |
| `ArcTo(PathArcTo)` | `PathArcTo { x: f32, y: f32, radius_x: f32, radius_y: f32, x_rotation: f32, large_arc: bool, sweep: bool }` | дуга: радиусы, поворот по x в градусах, `large_arc` — длинная/короткая дуга, `sweep` — true по часовой |
| `CubicTo(PathCubicTo)` | `PathCubicTo { x: f32, y: f32, control_1_x: f32, control_1_y: f32, control_2_x: f32, control_2_y: f32 }` | кубическая Безье |
| `QuadraticTo(PathQuadraticTo)` | `PathQuadraticTo { x: f32, y: f32, control_x: f32, control_y: f32 }` | квадратичная Безье |
| `Close` | — | замкнуть на стартовую точку |

Пример построения (из unit-тестов path.rs):

```rust
use slint::path::{PathData, PathElement, PathMoveTo, PathLineTo};
let l_shape = PathData::Elements([
    PathElement::MoveTo(PathMoveTo { x: 0., y: 0. }),
    PathElement::LineTo(PathLineTo { x: 10., y: 0. }),
    PathElement::LineTo(PathLineTo { x: 10., y: 10. }),
].as_slice().into());
```

### PathDataIterator и FittedPath

- `PathDataIterator::iter(&self) -> impl Iterator<Item = lyon_path::Event<lyon_path::math::Point, lyon_path::math::Point>> + '_`.
- `fit(&mut self, width: f32, height: f32, viewbox: Option<lyon_path::math::Box2D>, style: ImageFit)` — масштабирует путь в width/height (viewbox или bbox пути); `ImageFit::Contain→Min`, `Cover→Max`, `Fill→Stretch`, `Preserve` — без изменений.
- `to_fitted_path(&self, offset: LogicalVector) -> FittedPath` — путь + измерения длины.
- `FittedPath::sample_at(&self, t: f32) -> Option<(Point2D<f32, LogicalPx>, f32)>` — точка и угол касательной при `t` (нормирован 0..1, значения вне — wrap через rem_euclid); `None` для пути нулевой длины. Используется `Path`-анимациями (движение вдоль пути).

Источник: `internal/core/graphics/path.rs`
rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

## BorderRadius

`pub struct BorderRadius<T, U> { pub top_left: T, pub top_right: T, pub bottom_right: T, pub bottom_left: T, pub _unit: PhantomData<U> }` (`#[doc(hidden)] _unit`; порядок углов — CSS-конвенция TL, TR, BR, BL). Внутренний тип; в `i_slint_core::graphics` реэкспортируется через `pub use border_radius::*`.

Конструкторы и методы:

- `const fn new(top_left: T, top_right: T, bottom_right: T, bottom_left: T) -> Self`.
- `from_lengths(top_left: Length<T, U>, top_right: ..., bottom_right: ..., bottom_left: ...) -> Self`.
- `new_uniform(all: T) -> Self` (T: Copy); `from_length(all: Length<T, U>) -> Self`.
- `is_uniform(&self) -> bool` (T: ApproxEq) — все радиусы равны (приближённо).
- `as_uniform(&self) -> Option<T>` (T: Copy + ApproxEq).
- `is_zero(&self) -> bool` (T: ApproxEq + Zero).
- `outer(&self, half_border_width: Length<T, U>) -> Self` (T: Copy + PartialOrd + Zero) — радиус положительного угла не меньше полширины рамки.
- `inner(&self, half_border_width: Length<T, U>) -> Self` (T: + Sub + Zero) — из радиусов вычтена полширина рамки, min 0.
- `spread(&self, spread: T) -> Self` (T: Copy + PartialOrd + Add + Sub + Mul + Div + Zero + One) — CSS-растяжение рамки box-shadow.
- `fit_to(&self, size: euclid::Size2D<f32, U>) -> Self` (только `BorderRadius<f32, U>`) — уменьшить радиусы общим множителем, чтобы соседние углы сошлись по стороне (CSS corner-overlap).
- `min(self, other: Self) -> Self` / `max(self, other: Self) -> Self` (T: PartialOrd).
- `cast<NewT: NumCast>(self) -> BorderRadius<NewT, U>`; `try_cast<NewT: NumCast>(self) -> Option<BorderRadius<NewT, U>>` (T: NumCast + Copy).
- Трейты: `Copy/Clone/Eq/PartialEq/Debug/Default/Zero`, `Add/Sub/Mul/Div` (+`Assign`) покоординатно и с `euclid::Scale`.

`pub trait ApproxEq<Eps> { fn approx_eq(&self, other: &Self) -> bool; }` — реализован для `i16`, `i32` (eps = 0) и `f32` (eps = `f32::EPSILON`); на нём основаны `is_uniform`/`as_uniform`/`is_zero`.

Источник: `internal/core/graphics/border_radius.rs`
rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

## Шрифтовые ресурсы (font_collection)

Внутренний модуль `i_slint_core::font_collection` (файл `internal/core/font_collection.rs`):

- `pub struct PrefetchGuard` — не `Send` (`PhantomData<*const ()>`); `Drop` выбрасывает предзагрузку.
- `pub fn prefetch() -> Option<PrefetchGuard>` — `#[must_use]`; при `std` + feature (shared-parley) + не-wasm и отсутствии инициализированного `SlintContext` запускает поток `slint-font-collection`, заранее строящий системную fontique-коллекцию; вернуть/использовать её можно только на том же потоке. На остальных конфигурациях возвращает `None`.
- `pub fn supply(collection: sharedfontique::fontique::Collection) -> Result<(), crate::api::PlatformError>` (shared-parley) — подменить коллекцию до инициализации платформы; ошибка `PlatformError::...AlreadySet`, если платформа уже создана.

Публичный API — `slint::fontique_013` (feature (unstable-fontique-013); нестабильный модуль, может меняться между минорными релизами):

- `pub use i_slint_common::sharedfontique::fontique;` — реэкспорт fontique.
- `shared_collection() -> fontique::Collection` — клон коллекции текущего потока (shared storage): регистрируйте шрифты и fallbacks в ней, Slint их увидит.
- `set_shared_collection(collection: fontique::Collection) -> Result<(), PlatformError>` — задать коллекцию до инициализации платформы (до создания компонента или `set_platform()`).

Пример из doc (регистрация скачанного шрифта для японского):

```rust
use slint::fontique_013::fontique;

fn main() {
    let downloaded_font: Vec<u8> = todo!("Download https://somewebsite.com/font.ttf");
    let blob = fontique::Blob::new(std::sync::Arc::new(downloaded_font));
    let mut collection = slint::fontique_013::shared_collection();
    let fonts = collection.register_fonts(blob, None);
    collection.append_fallbacks(
        fontique::FallbackKey::new(fontique::Script::from_bytes(*b"Hira"), None),
        fonts.iter().map(|x| x.0));
    // ...
}
```

Коллекция без системных шрифтов (свой дефолтный шрифт приложения):

```rust
use slint::fontique_013::fontique;
let mut collection = fontique::Collection::new(fontique::CollectionOptions {
    system_fonts: false, ..Default::default() });
let font_data = std::fs::read("fonts/MyFont.ttf")?;
let fonts = collection.register_fonts(fontique::Blob::new(std::sync::Arc::new(font_data)), None);
collection.set_generic_families(fontique::GenericFamily::SansSerif,
    fonts.iter().map(|(family_id, _)| *family_id));
slint::fontique_013::set_shared_collection(collection)?;
```

Рекомендованный путь для статических шрифтов — компиляция в `.slint` (см. `FontHandling` в [slint-rust-api](slint-rust-api.md)).

Источник: `internal/core/font_collection.rs`, `api/rs/slint/lib.rs`
rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

## Связанные файлы памяти

- [slint-rust-api](slint-rust-api.md) — публичный API crate `slint` (компоненты, свойства, окна, model-типы).
- [slint-lang-types](slint-lang-types.md) — типы языка `.slint` (image/color/brush/пути на стороне разметки).

## Источники

- `internal/core/graphics/image.rs` (Image, SharedPixelBuffer, SharedImageBuffer, LoadImageError, ImageCacheKey, BorrowedOpenGLTexture, WGPUTexture, fit/fit9slice)
- `internal/core/graphics/image/animated.rs` (AnimatedImage, pub surface)
- `internal/core/graphics/image/cache.rs` (кэш, `cached<T>`)
- `internal/core/graphics/color.rs` (Color, RgbaColor, HsvaColor, OklchColor)
- `internal/common/color_parsing.rs` (named_colors, parse_color_literal)
- `internal/core/graphics/brush.rs` (Brush, градиенты, GradientStop, resolve_brush)
- `internal/common/gradient_color_space.rs` (GradientColorSpace)
- `internal/core/graphics/path.rs` (PathData, PathElement, PathDataIterator, FittedPath)
- `internal/core/graphics/border_radius.rs` (BorderRadius, ApproxEq)
- `internal/core/font_collection.rs` (PrefetchGuard, prefetch, supply)
- `api/rs/slint/lib.rs` (Send+Sync-проверки, модуль fontique_013)
- `internal/core/graphics.rs` (реэкспорты модуля graphics)
