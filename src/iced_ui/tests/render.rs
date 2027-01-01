//! 화면을 읽지 않고 Iced의 실제 위젯을 합성 시험 무늬와 함께 그린다.
use super::*;
use iced::{
    advanced::{
        layout,
        renderer::{Headless, Style},
        widget::Tree,
        Layout, Renderer as _,
    },
    Pixels, Rectangle, Renderer, Theme,
};

fn target(app: &Trial) -> (window::Id, Size) {
    match &app.popup {
        Some(menu) => (menu.id, tray::SIZE),
        None => (app.card.key.id, card::layout(app).size),
    }
}

fn frame(app: &Trial, renderer: &mut Renderer, theme: &Theme) -> image::RgbaImage {
    frame_at(app, renderer, theme, 2.)
}

#[test]
#[ignore = "Renders MCP panels with wgpu and synthetic pixels only"]
fn preview_mcp_panels() {
    let runtime = iced::executor::Default::new().unwrap();
    let mut renderer = runtime.block_on(<Renderer as Headless>::new(native::FONT, Pixels(16.), None)).unwrap();
    for lang in [Language::Korean, Language::English] {
        let (_dir,mut app) = desktop();
        app.lang = lang;
        app.prefs.mcp_enabled = true;
        let _ = app.show(Page::Ai);
        render(&app,&mut renderer,&Theme::Light,"mcp");
        let (req,_response) = crate::mcp::Request::new(crate::mcp::Tool::Region);
        let id = req.id;
        let _ = app.mcp_request(Ok(req));
        render(&app,&mut renderer,&Theme::Dark,"mcp-request");
        app.mcp.as_mut().unwrap().stage = ai::Stage::Preparing;
        let pixels = image::RgbaImage::from_fn(400,220,|x,y| image::Rgba([x as u8,y as u8,132,255]));
        let preview = ai::Preview::encode([Ok(pixels)]).unwrap();
        let _ = app.mcp_preview(id,Ok(Arc::new(preview)));
        render(&app,&mut renderer,&Theme::Light,"mcp-review");
    }
}

#[test]
#[ignore="Renders synthetic video controls and checks local approval only"]
fn preview_video_story(){
    use crate::storage::video::{self as media,Options,Stage,Session};
    use crate::mcp::{Request,Tool};
    let runtime=iced::executor::Default::new().unwrap();
    let mut renderer=runtime.block_on(<Renderer as Headless>::new(native::FONT,Pixels(16.),None)).unwrap();
    for lang in [Language::Korean,Language::English]{
        let (root,mut app)=desktop();
        app.lang=lang;
        app.prefs.mcp_enabled=true;
        app.prefs.mcp_video=true;
        let _=app.show(Page::Video);
        app.video.clicks=true;
        app.video.navigation=true;
        app.video.cursor=true;
        app.video.effects=true;
        render(&app,&mut renderer,&Theme::Light,"video-effects");
        app.video.reset_options();
        let session=Session::new(23,Options::default());
        app.video.session=Some(session.clone());
        session.change(Stage::Ready);
        let _=app.show(Page::Video);
        render(&app,&mut renderer,&Theme::Light,"video-ready");
        session.change(Stage::Live);
        render(&app,&mut renderer,&Theme::Dark,"video-live");
        session.change(Stage::Saving);
        let movie=media::example(root.path());
        let _=app.update(Message::Video(video::Event::Done(23,Ok(movie.clone()))));
        assert_eq!(app.video.end,3000);
        render(&app,&mut renderer,&Theme::Light,"video-saved");
        let saved=frame(&app,&mut renderer,&Theme::Light);
        assert_ne!(saved.get_pixel(284,356),saved.get_pixel(453,356),"poster must be visible");
        assert!(matches!(click(&app,&renderer,150.,170.),Message::Press(_,_,Target::Video)));
        let (request,mut reply)=Request::new(Tool::Video);
        let id=request.id;
        let _=app.mcp_request(Ok(request));
        let _=app.mcp_intent(ai::Intent::Send(id));
        assert!(reply.try_recv().is_err());
        let _=app.mcp_intent(ai::Intent::PrepareVideo(id,true));
        let preview=media::share(&movie,0,3000,true,false).unwrap();
        let _=app.mcp_clip(id,Ok(preview.clone()));
        render(&app,&mut renderer,&Theme::Light,"video-review");
        let review=frame(&app,&mut renderer,&Theme::Light);
        assert_ne!(review.get_pixel(284,649),review.get_pixel(453,649),"MCP preview must be visible");
        let _=app.mcp_intent(ai::Intent::Send(id+1));
        assert!(reply.try_recv().is_err());
        let _=app.mcp_intent(ai::Intent::Send(id));
        assert_eq!(reply.try_recv().unwrap().unwrap(),preview.payload());
        assert!(app.mcp.is_none());
        assert_eq!(app.page,Page::Video);
        let (request,mut stale)=Request::new(Tool::Video);
        let id=request.id;
        let _=app.mcp_request(Ok(request));
        let _=app.mcp_intent(ai::Intent::PrepareVideo(id,true));
        let _=app.mcp_clip(id,Ok(preview));
        app.video.start=1500;
        let _=app.mcp_intent(ai::Intent::Send(id));
        assert!(stale.try_recv().unwrap().is_err());
    }
}
fn frame_at(app: &Trial, renderer: &mut Renderer, theme: &Theme, scale: f32) -> image::RgbaImage {
    let (id, size) = target(app);
    let area = Rectangle::with_size(size);
    let mut view = card::view(app, id);
    let mut tree = Tree::new(view.as_widget());
    let node = view.as_widget_mut().layout(&mut tree, renderer, &layout::Limits::new(Size::ZERO, size));
    assert_eq!(node.size(), size);
    // Iced는 첫 RedrawRequested에서 실제 버튼 상태를 정한다.
    view.as_widget_mut().update(
        &mut tree,
        &Event::Window(window::Event::RedrawRequested(Instant::now())),
        Layout::new(&node),
        mouse::Cursor::Unavailable,
        renderer,
        &mut iced::advanced::clipboard::Null,
        &mut iced::advanced::Shell::new(&mut vec![]),
        &area,
    );
    let surface = card::surface(theme);
    let style = Style { text_color: surface.text_color };
    let pixels = Size::new((size.width * scale) as u32, (size.height * scale) as u32);
    renderer.reset(area);
    view.as_widget().draw(
        &tree,
        renderer,
        theme,
        &style,
        Layout::new(&node),
        mouse::Cursor::Unavailable,
        &area,
    );
    let bytes = Headless::screenshot(renderer, pixels, scale, surface.background_color);
    assert_ne!(surface.background_color, surface.text_color);
    image::RgbaImage::from_raw(pixels.width, pixels.height, bytes).unwrap()
}

// 2배율 렌더링에서 사진이나 강조 버튼이 아닌 로고 영역의 민트색만 검사한다.
fn logo_visible(pixels: &image::RgbaImage, left: u32, top: u32, width: u32) -> bool {
    let mut mint = 0;
    for y in top * 2..(top + 28) * 2 {
        for x in left * 2..(left + width) * 2 {
            let [r, g, b, _] = pixels.get_pixel(x, y).0;
            if r < 150 && g > 190 && b > 140 {
                mint += 1;
            }
        }
    }
    mint > 400
}

fn render(app: &Trial, renderer: &mut Renderer, theme: &Theme, name: &str) {
    // 같은 뷰를 세 번 그리는 대신 매번 뷰를 새로 만들고 첫 프레임을 검사한다.
    let mut pixels = image::RgbaImage::default();
    for n in 1..=3 {
        pixels = frame(app, renderer, theme);
        assert!(logo_visible(&pixels, 12, 12, 28), "{name} 헤더 로고 · {n}번째 프레임");
        if app.page == Page::Main && app.thumbnails.len() >= 2 {
            let top = pixels.height() / 2 - 83;
            assert!(logo_visible(&pixels, 90, top, 80), "{name} 묶음 로고 · {n}번째 프레임");
        }
    }
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("artifacts/009-{}", std::env::consts::OS))
        .join(if app.lang == Language::English { "en" } else { "ko" });
    std::fs::create_dir_all(&out).unwrap();
    pixels.save(out.join(format!("{name}.png"))).unwrap();
    // Render the same app view at native Store density using only the fixture.
    if matches!(name, "video" | "video-ready" | "video-saved" | "video-review")
        && std::env::var("SNAPPERDROP_STORE_VIDEO").as_deref() == Ok("run")
    {
        let store = out.join("store");
        std::fs::create_dir_all(&store).unwrap();
        let full = frame_at(app, renderer, theme, 4.);
        assert_eq!(full.width(), 1440);
        full.save(store.join(format!("{name}.png"))).unwrap();
    }
}

// 사진별로 능선의 위치를 바꿔 순서를 구분할 수 있는 합성 시험 무늬다.
fn pattern(index: usize) -> iced::widget::image::Handle {
    let pixels = image::RgbaImage::from_fn(672, 420, |x, y| {
        let t = y as f32 / 420.;
        let u = x as f32 / 672.;
        let phase = index as f32 + u * 6.;
        let mut rgb = [62. + t * 260., 116. + t * 122., 211. - t * 90.];
        if (u - 0.72).powi(2) * 2.56 + (t - 0.48).powi(2) < 0.005 {
            rgb = [255., 248., 219.];
        }
        for (i, shade) in
            [[117., 119., 169.], [74., 92., 144.], [40., 65., 108.], [22., 40., 73.]].iter().enumerate()
        {
            let h = 0.58
                + 0.092 * i as f32
                + 0.09 * (phase + 1.7 * i as f32).cos()
                + 0.018 * (3. * phase + i as f32).sin();
            if t > h {
                rgb = *shade;
            }
        }
        image::Rgba([rgb[0] as u8, rgb[1] as u8, rgb[2] as u8, 255])
    });
    iced::widget::image::Handle::from_rgba(672, 420, pixels.into_raw())
}

// 실제 좌표에서 나온 메시지만 검사한다. 클립보드·캡처·외부 드래그를 실행하지 않는다.
fn click(app: &Trial, renderer: &Renderer, x: f32, y: f32) -> Message {
    use iced::advanced::{clipboard, Shell};
    let (id, size) = target(app);
    let mut view = card::view(app, id);
    let mut tree = Tree::new(view.as_widget());
    let node = view.as_widget_mut().layout(&mut tree, renderer, &layout::Limits::new(Size::ZERO, size));
    let mut messages = Vec::new();
    for event in
        [mouse::Event::ButtonPressed(mouse::Button::Left), mouse::Event::ButtonReleased(mouse::Button::Left)]
    {
        view.as_widget_mut().update(
            &mut tree,
            &Event::Mouse(event),
            Layout::new(&node),
            mouse::Cursor::Available(Point::new(x, y)),
            renderer,
            &mut clipboard::Null,
            &mut Shell::new(&mut messages),
            &Rectangle::with_size(size),
        );
    }
    assert_eq!(messages.len(), 1, "({x}, {y})");
    messages.pop().unwrap()
}

#[test]
#[ignore = "wgpu 어댑터와 한글 글꼴이 필요한 오프스크린 메뉴 검사"]
fn preview_tray_menu() {
    use tray::Item;
    let runtime = iced::executor::Default::new().unwrap();
    let mut renderer =
        runtime.block_on(<Renderer as Headless>::new(native::FONT, Pixels(16.), None)).unwrap();
    for locale in [Locale::Korean, Locale::English] {
        let (_root, mut app) = desktop();
        app.lang = locale.language();
        app.prefs.locale = locale;
        let id = open_tray(&mut app);
        app.keys = [true; 4];
        let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("artifacts/010-{}", std::env::consts::OS))
            .join(if app.lang == Language::English { "en" } else { "ko" });
        std::fs::create_dir_all(&out).unwrap();
        for (name, theme) in [("light", Theme::Light), ("dark", Theme::Dark)] {
            let image = frame(&app, &mut renderer, &theme);
            assert!(logo_visible(&image, 14, 12, 26));
            image.save(out.join(format!("{name}.png"))).unwrap();
        }
        app.keys = [true, false, false, false];
        app.prefs.capture.key = crate::preferences::Key::Function(7);
        let _ = app.update(menu_key(id, keyboard::key::Named::ArrowDown));
        frame(&app, &mut renderer, &Theme::Dark).save(out.join("fallback.png")).unwrap();
        for (y, action) in
            [(75., Item::Capture), (111., Item::Recent), (160., Item::Settings), (196., Item::Video), (236., Item::Quit)]
        {
            for x in [20., 80., 251.] {
                assert!(matches!(click(&app, &renderer, x, y), Message::TrayAction(target, item)
                if target == id && item == action));
            }
        }
    }
}

fn check_single(app: &mut Trial, renderer: &Renderer) {
    let at = |x, y| click(app, renderer, x, y);
    assert!(matches!(at(160., 120.), Message::Press(_, _, Target::Photo(0))));
    assert!(matches!(at(43., 287.), Message::Control(_, _, Control::Copy(0))));
    assert!(matches!(at(113., 287.), Message::Control(_, _, Control::Edit(editor::Command::Open))));
    assert!(matches!(at(306., 287.), Message::Control(_, _, Control::Capture(true))));
    assert!(matches!(at(237., 26.), Message::Control(_, _, Control::Page(Page::Settings))));
    assert!(matches!(at(269., 26.), Message::Control(_, _, Control::Page(Page::History))));
    assert!(matches!(at(333., 26.), Message::Close(_)));
    let menu = at(301., 26.);
    assert!(matches!(menu, Message::Control(_, _, Control::Menu(true))));
    let _ = app.update(menu);
    assert!(matches!(click(app, renderer, 210., 63.), Message::Control(_, _, Control::Capture(false))));
    assert!(matches!(click(app, renderer, 210., 90.), Message::Control(_, _, Control::Page(Page::Tools))));
    assert!(matches!(click(app, renderer, 210., 122.), Message::Control(_, _, Control::Page(Page::Settings))));
    assert!(matches!(click(app, renderer, 210., 154.), Message::Control(_, _, Control::Page(Page::Forget))));
    let dismiss = click(app, renderer, 45., 95.);
    assert!(matches!(dismiss, Message::Control(_, _, Control::Menu(false))));
    let _ = app.update(dismiss);
}

#[test]
#[ignore = "wgpu 어댑터와 한글 글꼴이 필요한 오프스크린 화면 검사"]
fn preview_card_states() {
    let runtime = iced::executor::Default::new().unwrap();
    let mut renderer =
        runtime.block_on(<Renderer as Headless>::new(native::FONT, Pixels(16.), None)).unwrap();
    for locale in [Locale::Korean, Locale::English] {
        let (_root, mut app) = desktop();
        app.lang = locale.language();
        app.prefs.locale = locale;
        app.keys = [true; 4];
        render(&app, &mut renderer, &Theme::Light, "empty");
        capture_example(&mut app, Instant::now(), Capture::New {}, 160, 100);
        app.thumbnails[0] = pattern(0);
        render(&app, &mut renderer, &Theme::Light, "light");
        render(&app, &mut renderer, &Theme::Dark, "dark");
        let _ = app.control(Control::Menu(true));
        render(&app, &mut renderer, &Theme::Dark, "menu");
        let _ = app.control(Control::Menu(false));
        check_single(&mut app, &renderer);
        for n in 2..=5 {
            let mode = append(&app);
            capture_example(&mut app, Instant::now(), mode, 160, 100);
            app.thumbnails = (0..n).map(pattern).collect();
            render(&app, &mut renderer, &Theme::Dark, &format!("bundle-{n}"));
            let h = card::layout(&app).size.height;
            assert!(matches!(click(&app, &renderer, 40., 85.), Message::Press(_, _, Target::Photo(0))));
            assert!(matches!(click(&app, &renderer, 180., h - 68.), Message::Press(_, _, Target::Bundle)));
            if n < LIMIT {
                assert!(matches!(
                    click(&app, &renderer, 306., h - 26.),
                    Message::Control(_, _, Control::Capture(true))
                ));
            }
        }
        for (page, name) in [
            (Page::Settings, "settings"),
            (Page::Tools, "tools"),
            (Page::Video, "video"),
            (Page::History, "history"),
            (Page::Folded, "folded"),
            (Page::Forget, "forget"),
            (Page::Clear, "clear"),
            (Page::Reveal, "reveal"),
        ] {
            let _ = app.show(page);
            render(&app, &mut renderer, &Theme::Light, name);
            if page == Page::Folded {
                let settings = click(&app, &renderer, 199., 28.);
                assert!(matches!(settings, Message::Control(_, _, Control::Page(Page::Settings))));
                let _ = app.update(settings);
                assert_eq!(app.page, Page::Settings);
                let _ = app.show(Page::Folded);
                let expand = click(&app, &renderer, 80., 28.);
                let _ = app.update(expand);
                assert_eq!(app.page, Page::Main);
                let settings = click(&app, &renderer, 237., 26.);
                let _ = app.update(settings);
                assert_eq!(app.page, Page::Settings);
            }
            if page == Page::Settings {
                app.updater.portable = true;
                let _ = app.show(Page::Settings);
                let y = card::layout(&app).size.height - 34.;
                assert!(matches!(click(&app, &renderer, 262., y), Message::Control(_, _, Control::Quit)));
                if app.updater.portable {
                    use super::super::updates::Intent;
                    assert!(matches!(
                        click(&app, &renderer, 260., 405.),
                        Message::Control(_, _, Control::Update(Intent::Check))
                    ));
                    assert!(matches!(
                        click(&app, &renderer, 21., 405.),
                        Message::Control(_, _, Control::Update(Intent::Automatic(false)))
                    ));
                    app.updater.preview_offer();
                    render(&app, &mut renderer, &Theme::Dark, "update");
                    assert!(matches!(
                        click(&app, &renderer, 260., 447.),
                        Message::Control(_, _, Control::Update(Intent::Download))
                    ));
                    app.updater.preview_ready();
                    render(&app, &mut renderer, &Theme::Light, "restart");
                    assert!(matches!(
                        click(&app, &renderer, 260., 447.),
                        Message::Control(_, _, Control::Update(Intent::Install))
                    ));
                }
                for (x, lang) in [(48., Locale::System), (175., Locale::Korean), (292., Locale::English)] {
                    assert!(
                        matches!(click(&app, &renderer, x, 100.), Message::Control(_, _, Control::Language(choice)) if choice == lang)
                    );
                }
                for (y, binding) in [(165., Binding::Capture), (204., Binding::Recent), (243., Binding::Copy)]
                {
                    assert!(
                        matches!(click(&app, &renderer, 200., y), Message::Control(_, _, Control::Record(which)) if which == binding)
                    );
                }
                #[cfg(windows)]
                {
                    use super::super::integration::{Intent, PrintStatus};
                    use crate::platform::native::integration::Login;
                    let enter = click(&app, &renderer, 89., y);
                    assert!(matches!(enter, Message::Control(_, _, Control::Windows(Intent::Open))));
                    let _ = app.update(enter);
                    assert_eq!(app.page, Page::Integration);
                    app.windows.login = Login::Off;
                    render(&app, &mut renderer, &Theme::Light, "windows");
                    assert!(matches!(
                        click(&app, &renderer, 287., 102.),
                        Message::Control(_, _, Control::Windows(Intent::Print(true)))
                    ));
                    app.windows.status = PrintStatus::Conflict;
                    app.windows.login = Login::Registered;
                    render(&app, &mut renderer, &Theme::Dark, "windows-retry");
                    for theme in [Theme::Dark, Theme::Light] {
                        for scale in [1., 1.5] {
                            let pixels = frame_at(&app, &mut renderer, &theme, scale);
                            assert_eq!(pixels.dimensions(), ((360. * scale) as u32, (516. * scale) as u32));
                            assert!(pixels.pixels().any(|p| p.0[1] > 190 && p.0[2] > 140 && p.0[0] < 150));
                        }
                    }
                    let back = click(&app, &renderer, 284., 25.);
                    assert!(matches!(back, Message::Control(_, _, Control::Windows(Intent::Back))));
                    let _ = app.update(back);
                    assert_eq!(app.page, Page::Settings);
                }
            }
        }
        let _ = app.show(Page::Main);
        let _ = app.edit(editor::Command::Open);
        render(&app, &mut renderer, &Theme::Dark, "editor");
    }
}

#[test]
#[ignore = "Renders support screens in both locales and themes using synthetic data"]
fn support_dpi_matrix() {
    use support::Section::*;
    let runtime = iced::executor::Default::new().unwrap();
    let mut renderer = runtime.block_on(<Renderer as Headless>::new(native::FONT, Pixels(16.), None)).unwrap();
    for (lang, folder) in [(Language::English, "en"), (Language::Korean, "ko")] {
        let (_root, mut app) = desktop();
        app.lang = lang;
        for page in [Welcome, Hub, Notes, Guide, Disk, Diagnostics] {
            let _ = app.show(Page::Support(page));
            if page == Diagnostics { let _ = app.help_intent(support::Intent::Review); }
            app.help.focus = Some(0);
            for theme in [Theme::Light, Theme::Dark] {
                for scale in [1., 1.25, 1.5, 2.] {
                    let pixels = frame_at(&app, &mut renderer, &theme, scale);
                    let size = target(&app).1;
                    assert_eq!(pixels.dimensions(), ((size.width*scale) as u32, (size.height*scale) as u32));
                    let center = pixels.get_pixel(pixels.width()/2, pixels.height()/2);
                    assert!(pixels.pixels().filter(|p| *p != center).count() > 500);
                    if scale == 2. {
                        let dir = std::path::Path::new("artifacts/020").join(folder);
                        std::fs::create_dir_all(&dir).unwrap();
                        pixels.save(dir.join(format!("{page:?}-{theme:?}.png"))).unwrap();
                    }
                }
            }
        }
    }
}
