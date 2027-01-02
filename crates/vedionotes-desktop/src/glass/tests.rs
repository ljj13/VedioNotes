use super::{capabilities, material, GlassMaterial::*, GlassQuality::*, GlassRenderer, Mode};
use crate::{scenes, state::AppState, theme::{DensityMode,Tokens},views};
use rune::{compose::Compositor, RenderTier, RendererKind, Runtime};

fn window(scene:&str, size:(f32,f32), scale:f32) -> Runtime<AppState> {
    let mut state=AppState::default();
    let (_,init)=scenes::SCENES.iter().find(|(key,_)|*key==scene).unwrap();
    init(&mut state);
    state.nav.reduce_motion=true;
    state.nav.glass_quality=High;
    let mut rt=Runtime::new(state,views::root_view,size,rune::Env::new(false,scale));
    rt.set_render_tier(Some(RenderTier::HardwareGpu));
    rt.frame(0.);
    rt
}

#[test]
fn optical_presets_obey_point_ranges_and_device_limit() {
    for (m,blur,bevel,depth,ca) in [
        (Clear,3.0..=7.,4.0..=8.,3.0..=8.,0.02..=0.06),
        (Thin,7.0..=12.,6.0..=12.,5.0..=10.,0.03..=0.08),
        (Regular,12.0..=20.,10.0..=16.,8.0..=16.,0.04..=0.1),
        (Sidebar,12.0..=20.,10.0..=16.,8.0..=16.,0.04..=0.1),
        (Thick,18.0..=28.,12.0..=20.,12.0..=20.,0.03..=0.08),
        (Floating,14.0..=22.,10.0..=16.,8.0..=16.,0.04..=0.1),
    ] {
        for dark in [false,true] {
            for scale in [1.,1.25,1.5,2.,4.] {
                let p=material::lens(m.payload(dark,Mode::High,false,false),scale,1.);
                if scale<=2. {assert!(blur.contains(&p.frost_blur_pt()));}
                assert!(p.frost_blur_pt()*scale<=64.001);
                assert!(bevel.contains(&p.bevel) && depth.contains(&p.depth));
                assert!(ca.contains(&p.dispersion) && (1.0..=1.04).contains(&p.magnification));
                assert!(p.preserve_backdrop_alpha && p.rim>0.);
                let lite=material::lens(m.payload(dark,Mode::Balanced,true,true),scale,0.5);
                assert_eq!((lite.dispersion,lite.frost_blur_pt(),lite.presence),(0.,0.,1.));
            }
        }
    }
    assert!((14.0..=22.).contains(&Floating.optics(false).radius));
}

#[test]
fn quality_and_accessibility_precede_device_preferences() {
    use rune_gpu::{Backend,DeviceType};
    for backend in [Backend::Metal,Backend::Vulkan,Backend::Dx12] {
        assert!(capabilities::native(backend,DeviceType::IntegratedGpu));
        assert!(capabilities::native(backend,DeviceType::DiscreteGpu));
        assert!(!capabilities::native(backend,DeviceType::Other));
        assert!(!capabilities::native(backend,DeviceType::VirtualGpu));
        assert!(!capabilities::native(backend,DeviceType::Cpu));
    }
    assert!(!capabilities::native(Backend::Noop,DeviceType::Other));
    let mut limits=rune_gpu::Limits::default();
    limits.max_storage_buffers_per_shader_stage=1;
    assert!(rune_fx::fx_support(&limits).is_err());
    limits.max_storage_buffers_per_shader_stage=2;
    assert!(rune_fx::fx_support(&limits).is_ok());
    for q in [Auto, High, Balanced, Low, Disabled] {
        assert_eq!(Mode::resolve(q,true,false,false,false),Mode::Opaque);
        assert_eq!(Mode::resolve(q,false,true,true,true),Mode::Opaque);
    }
    assert_eq!(Mode::resolve(Disabled,false,false,false,false),Mode::Off);
    assert_eq!(Mode::resolve(High,false,false,false,true),Mode::Fallback);
    assert_eq!(Mode::resolve(Auto,false,false,true,false),Mode::Balanced);
    assert_eq!(Mode::resolve(Auto,false,false,true,true),Mode::High);
    assert_eq!(Mode::resolve(Low,false,false,true,true),Mode::Blur);
}

#[test]
fn fallback_and_rest_do_not_require_a_gpu_or_redraw() {
    let mut comp=GlassRenderer::default();
    assert!(Compositor::<AppState>::supports_cpu(&comp));
    assert!(!Compositor::<AppState>::animating(&comp));
    Compositor::<AppState>::release_gpu(&mut comp);
    let mut rt=window("palette-dark",(960.,640.),1.25);
    assert!(rt.effect_slots().count()>=4);
    for slot in rt.effect_slots() {
        assert!(slot.backdrop);
        let rect=slot.instance.effect_fallback_rect().unwrap();
        assert_eq!(rect.rect,slot.rect);
        assert_eq!(rect.clip,slot.instance.clip);
    }
    rt.set_renderer_kind(RendererKind::Cpu);
    rt.invalidate();
    rt.frame(0.);
    assert_eq!(rt.effect_slots().count(),0);
    assert!(rt.find("command-palette-input").is_some());
    rt.set_renderer_kind(RendererKind::Gpu);
    rt.set_render_tier(Some(RenderTier::SoftwareGpu));
    rt.invalidate();
    rt.frame(0.);
    assert_eq!(rt.effect_slots().count(),0);
    rt.set_render_tier(Some(RenderTier::HardwareGpu));
    rt.set_system_reduced_transparency(true);
    rt.invalidate();
    rt.frame(0.);
    assert_eq!(rt.effect_slots().count(),0);
    rt.set_system_reduced_transparency(false);
    rt.set_system_increased_contrast(true);
    rt.invalidate();
    rt.frame(0.);
    assert_eq!(rt.effect_slots().count(),0);
    rt.set_system_increased_contrast(false);
    rt.invalidate();
    rt.frame(0.);
    assert!(rt.effect_slots().count()>=4);
}

#[test]
fn ordered_slots_and_real_hits_across_sizes_and_scale() {
    for size in [(860.,560.),(960.,640.),(1280.,800.),(1440.,900.),(1920.,1080.)] {
        for scale in [1.,1.25,1.5,2.] {
            let mut rt=window("home-light",size,scale);
            let sites:Vec<_>=rt.effect_slots().collect();
            assert!(sites.len()>=4 && sites.len()<=6,"{} sites at {size:?}",sites.len());
            assert!(sites.windows(2).all(|pair|pair[0].index<pair[1].index));
            for site in &sites {
                assert!((site.scale-scale).abs()<0.01);
                assert!(site.rect[2]>0. && site.rect[3]>0.);
                let [x,y,r,b]=site.instance.clip;
                assert!(r>x && b>y);
            }
            let title=sites.iter().find(|s|s.rect[2]>size.0*scale-1. && s.rect[1]==0.).unwrap();
            assert!((title.rect[3]/scale-crate::TITLEBAR_HEIGHT).abs()<=1.);
            drop(sites);
            rt.click("palette-open");
            assert!(rt.state.command_palette_open);
            rt.frame(0.02);
            assert!(rt.find("command-palette-input").is_some());
            assert_eq!(rt.effect_slots().last().unwrap().data[0],Thick as u8 as f32);
            rt.click("command-palette-item-2");
            assert_eq!(rt.state.nav.route,crate::state::Route::Library);
            rt.frame(0.02);
            assert!(rt.find("library-list-pane").is_some() || rt.find("library-reader-pane").is_some());
            assert!(rt.overflow_warnings().is_empty(),"{size:?} at {scale} {:?}",rt.overflow_warnings().iter().map(|w| &w.message).collect::<Vec<_>>());
        }
    }
}

#[test]
fn layered_scroll_and_settings_invalidation() {
    let mut rt=window("settings-ai-openai-profiles",(1280.,800.),1.25);
    let ([_,y,_,h],_)=rt.presented("settings-scroll-模型服务").unwrap();
    let ([_,bar,_,_],_)=rt.presented("provider-fixed-save-bar").unwrap();
    assert!(y+h>bar);
    rt.wheel(1220.,420.,-380.);
    rt.frame(0.1);
    assert!(rt.scroll_offset_f64("settings-scroll-模型服务").unwrap().1>0.);
    assert_eq!(rt.presented("provider-fixed-save-bar").unwrap().0[1],bar);
    rt.click("catalog-save-btn");
    assert!(!rt.state.toasts.is_empty());

    let mut rt=window("settings-appearance",(1280.,900.),1.);
    rt.click("appearance-glass-2");
    rt.frame(0.);
    assert_eq!(rt.state.nav.glass_quality,Balanced);
    assert!(rt.effect_slots().all(|s|material::lens(s.data,s.scale,s.opacity).dispersion==0.));
    rt.click("appearance-reduce-transparency-switch");
    rt.frame(0.);
    assert!(rt.state.nav.reduce_transparency);
    assert_eq!(rt.effect_slots().count(),0);
}

#[test]
fn lab_switches_isolate_filter_geometry_and_spectrum() {
    let mut rt=window("glass-lab",(1280.,800.),1.);
    for n in [0,1,2,3,4,0] {
        rt.click(&format!("lab-mode-{n}"));
        rt.frame(0.);
        if n<2 {assert_eq!(rt.effect_slots().count(),0);continue;}
        let s=rt.effect_slots().next().unwrap();
        let p=material::lens(s.data,s.scale,s.opacity);
        assert!(p.frost_blur_pt()>0.);
        assert_eq!(p.depth>0.,n>=3);
        assert_eq!(p.dispersion>0.,n==4);
        assert_eq!(p.rim>0.,n==4);
    }
}

#[test]
fn contrast_after_linear_shader_transfer_at_body_extremes() {
    // A neutral ramp in the interior, beyond the specular band, at full presence.
    // Include the shader's transfer, grain bound, tint, veil, and sky baseline.
    for dark in [false,true] {
        let mut t=Tokens::resolve(dark,1.,DensityMode::Comfortable);
        t.glass=Mode::High;
        super::adapt_contrast(&mut t);
        for m in [Thin,Regular,Thick,Floating,Sidebar] {
            let p=material::lens(m.payload(dark,t.glass,false,false),1.,1.);
            let u=(p.frost/0.6).min(1.);
            let k=u*u*(3.-2.*u);
            let lum=|rgb:[f32;3]|0.2126*rgb[0]+0.7152*rgb[1]+0.0722*rgb[2];
            for v in [0.0_f32,0.5,1.] {
                let e=v*(1.-0.32*k)+0.11*k + if dark {0.007} else {-0.007};
                let c=((e+0.055)/1.055).powf(2.4);
                let bg=lum(p.tint.0.map(|tint| {
                    let tinted=c*(1.-p.tint_amount+tint*p.tint_amount);
                    (tinted*(1.-p.veil)+p.veil*tint)*0.96+p.rim*0.004
                }));
                for (fg,min) in [(t.text,4.5),(t.text_muted,4.5),(t.text_secondary,4.5),(t.border_focus,3.),(t.border,3.)] {
                    let fg=lum([fg.r,fg.g,fg.b]);
                    let ratio=(fg.max(bg)+0.05)/(fg.min(bg)+0.05);
                    assert!(ratio>=min,"{m:?} dark={dark} contrast={ratio}");
                }
            }
        }
    }
}

#[test]
fn daylight_keeps_blur_and_separates_the_sidebar_from_white_glass() {
    for mode in [Mode::High, Mode::Balanced] {
        let lens = |m: super::GlassMaterial, dark| {
            material::lens(m.payload(dark, mode, false, false), 1.5, 1.)
        };
        for m in [Thin, Regular, Thick, Floating, Sidebar] {
            let day = lens(m, false);
            let night = lens(m, true);
            assert!((day.frost_blur_pt() - night.frost_blur_pt()).abs() < 0.001);
            assert!(day.frost < 0.1 && day.shadow < night.shadow);
            assert_eq!(day.depth, night.depth);
            assert_eq!(day.dispersion, night.dispersion);
            assert_eq!(day.tint_amount, 0.);
            let [r, g, b] = day.tint.0;
            if m == Sidebar {
                assert!(r < g && g < b);
            } else {
                assert!(r == g && g == b);
            }
        }
        assert!(lens(Thin, false).rim > 0.15);
        assert_eq!(lens(Sidebar, true).tint, lens(Regular, true).tint);
    }
}

#[test]
fn blur_only_and_off_have_no_lens_or_second_filter() {
    let mut rt = window("palette-dark", (1280., 800.), 1.5);
    assert!(rt.elements().iter().all(|e| e.backdrop_blur == 0.));
    assert_eq!(rt.effect_backdrops().len(), rt.effect_slots().count());
    for quality in [Low, Disabled] {
        rt.state.nav.glass_quality = quality;
        rt.invalidate();
        rt.frame(0.);
        assert_eq!(rt.effect_slots().count(), 0);
        let blurs = rt.elements().iter().filter(|e| e.backdrop_blur > 0.).count();
        if quality == Low {
            assert_eq!(blurs, 3, "only sidebar, titlebar and palette");
        } else {
            assert_eq!(blurs, 0);
        }
        assert!(rt.find("command-palette-input").is_some());
    }
}

#[test]
fn sidebar_drag_and_focus_keep_document_clear_of_controls() {
    let mut rt = window("library-light", (1440., 900.), 1.25);
    let (x, y) = rt.find("sidebar-resizer").unwrap();
    let start = rt.state.nav.sidebar_width;
    rt.pointer_down(x, y);
    rt.pointer_move(x + 40., y);
    rt.pointer_up(x + 40., y);
    rt.frame(0.05);
    assert_eq!(rt.state.nav.sidebar_width, start + 40.);
    assert!(!rt.state.nav.sidebar_resizing);
    let ([left, ..], _) = rt.presented("library-list-pane").unwrap();
    assert!(left >= rt.state.nav.sidebar_width);
    assert!(rt.find("reading-tools").is_some());
    rt.click("lib-focus-toggle");
    rt.frame(0.05);
    assert!(rt.state.library.focus_mode);
    assert!(rt.find("sidebar").is_none() && rt.find("workspace-art").is_none());
    assert_eq!(rt.effect_slots().count(), 0);
    assert!(rt.find("lib-focus-toggle").is_some());
}

#[test]
fn lab_drag_scroll_switches_and_recording_are_independent() {
    let mut rt = window("glass-lab", (1280., 800.), 1.);
    rt.pointer_down(990., 350.);
    rt.pointer_move(1022., 350.);
    rt.pointer_up(1022., 350.);
    rt.frame(0.02);
    assert_eq!(rt.state.glass_lab.unwrap().offset, 32.);
    let before = rt.presented("lab-lens").unwrap();
    rt.wheel(1000., 380., -200.);
    rt.frame(0.1);
    assert!(rt.scroll_offset_f64("lab-scroll").unwrap().1 > 0.);
    assert_eq!(rt.presented("lab-lens").unwrap(), before);
    rt.click("lab-switch-2");
    rt.frame(0.);
    assert!(!rt.state.glass_lab.unwrap().dispersion);
    rt.click("lab-switch-1");
    rt.frame(0.);
    assert!(!rt.state.glass_lab.unwrap().refraction);
    rt.click("lab-switch-0");
    rt.frame(0.);
    assert_eq!(rt.effect_slots().count(), 0);
    assert_eq!(rt.state.glass_lab.unwrap().offset, 32.);
    for second in 0..=7 {
        let lab = super::lab::Lab::timeline(second as f64);
        assert_eq!(lab.stage, second.min(4));
        assert_eq!(lab.demo, second < 7);
    }
}

#[test]
fn material_contrast_floor_and_reduced_motion_at_high_dpi() {
    for (m,light,dark) in [
        (Clear,0.12..=0.28,0.18..=0.35),
        (Thin,0.35..=0.55,0.73..=0.75),
        (Regular,0.48..=0.68,0.58..=0.75),
        (Sidebar,0.48..=0.68,0.58..=0.75),
        (Thick,0.65..=0.80,0.72..=0.85),
        (Floating,0.45..=0.65,0.55..=0.75),
    ] {
        for (night,range) in [(false,light),(true,dark)] {
            let data = m.payload(night,Mode::High,true,m==Clear);
            let p = material::lens(data,2.,0.43);
            assert!(range.contains(&p.veil));
            assert!(p.tint_amount < 0.14 && p.shadow <= 0.14 && p.rim < 0.25);
            assert!(p.dispersion < 0.05 && p.magnification < 1.01);
            assert!(!material::responsive(data));
            assert_eq!(p.presence,1.);
        }
    }
}

#[test]
fn frame_feedback_changes_only_when_visible_or_quality_changes() {
    use capabilities::{Draw,Feedback};
    let mut feedback = Feedback::default();
    let failure = Draw::Failed("背景采样不可用");
    assert!(feedback.publish(failure,None,true));
    assert!(!feedback.publish(failure,None,true));
    assert!(feedback.publish(Draw::Lens(Mode::High),None,true));
    assert!(!feedback.publish(Draw::Cpu,None,false));
    assert_eq!(feedback.last,Some(Draw::Cpu));
}

#[test]
fn automatic_quality_steps_down_and_recovers_one_level_at_a_time() {
    use capabilities::{Draw, Pace};
    let mut pace = Pace::default();
    let timing = capabilities::Timing { refresh_hz: Some(60.), gpu_us: None };
    for _ in 0..59 { pace.sample(0.03,true,Draw::Lens(Mode::High), timing); }
    assert_eq!(pace.ceiling,None);
    pace.sample(0.03,true,Draw::Lens(Mode::High), timing);
    assert_eq!(pace.ceiling,Some(Mode::Balanced));
    for _ in 0..60 { pace.sample(0.025,true,Draw::Lens(Mode::Balanced), timing); }
    assert_eq!(pace.ceiling,Some(Mode::Blur));
    for _ in 0..149 { pace.sample(1./60.,true,Draw::NativeBlur, timing); }
    assert_eq!(pace.ceiling,Some(Mode::Blur));
    pace.sample(1./60.,true,Draw::NativeBlur, timing);
    assert_eq!(pace.ceiling,Some(Mode::Balanced));
    for _ in 0..150 { pace.sample(1./60.,true,Draw::Lens(Mode::Balanced), timing); }
    assert_eq!(pace.ceiling,None);
    for _ in 0..120 {
        pace.sample(1.5,true,Draw::Lens(Mode::High), timing);
        pace.sample(0.032,false,Draw::Lens(Mode::High), timing);
    }
    assert_eq!(pace.ceiling,None);
}

#[test]
fn sustained_stalls_count_but_idle_and_manual_frames_break_the_streak() {
    use capabilities::{Draw, Pace, Timing};
    let draw = Draw::Lens(Mode::High);
    let timing = Timing { refresh_hz: Some(60.), gpu_us: None };
    for dt in [0.051, 0.080, 0.250, 0.5] {
        let mut pace = Pace::default();
        for _ in 0..59 { pace.sample(dt, true, draw, timing); }
        pace.sample(1.5, true, draw, timing);
        for _ in 0..59 { pace.sample(dt, true, draw, timing); }
        assert_eq!(pace.ceiling, None);
        pace.sample(dt, true, draw, timing);
        assert_eq!(pace.ceiling, Some(Mode::Balanced));
        pace.sample(dt, false, draw, timing);
        assert_eq!(pace.ceiling, None);
    }
}

#[test]
fn normal_thirty_hz_is_healthy_but_missed_refreshes_still_count() {
    use capabilities::{Draw, Pace, Timing};
    for refresh_hz in [Some(30.), Some(29.97), None, Some(f64::NAN)] {
        let timing = Timing { refresh_hz, gpu_us: None };
        let mut pace = Pace::default();
        for i in 0..150 {
            let dt = if i % 2 == 0 { 0.032 } else { 0.035 };
            pace.sample(dt, true, Draw::Lens(Mode::High), timing);
        }
        assert_eq!(pace.ceiling, None);
        for _ in 0..60 { pace.sample(2./30., true, Draw::Lens(Mode::High), timing); }
        assert_eq!(pace.ceiling, Some(Mode::Balanced));
        for _ in 0..150 { pace.sample(1./30., true, Draw::Lens(Mode::Balanced), timing); }
        assert_eq!(pace.ceiling, None);
    }
}

#[test]
fn gpu_timestamps_distinguish_render_pressure_from_scheduling_jitter() {
    use capabilities::{Draw, Pace, Timing};
    for (hz, dt, gpu_us, expected) in [
        (60., 0.025, Some(4_000), None),
        (60., 0.016, Some(19_000), Some(Mode::Balanced)),
        (30., 0.033, Some(19_000), None),
        (60., 0.080, Some(4_000), Some(Mode::Balanced)),
        (60., 0.025, Some(0), Some(Mode::Balanced)),
    ] {
        let mut pace = Pace::default();
        let timing = Timing { refresh_hz: Some(hz), gpu_us };
        for _ in 0..60 { pace.sample(dt, true, Draw::Lens(Mode::High), timing); }
        assert_eq!(pace.ceiling, expected);
    }
}

#[test]
fn automatic_cap_never_overrides_manual_modes_or_accessibility() {
    let mut rt = window("home-light",(1440.,900.),2.);
    rt.state.glass_feedback.ceiling=Some(Mode::Blur);
    for (quality,lenses) in [(Auto,false),(High,true),(Balanced,true),(Low,false),(Disabled,false)] {
        rt.state.nav.glass_quality=quality;
        rt.invalidate();
        rt.frame(0.);
        assert_eq!(rt.effect_slots().count()>0,lenses);
        rt.set_system_increased_contrast(true);
        rt.invalidate();
        rt.frame(0.);
        assert_eq!(rt.effect_slots().count(),0);
        assert!(rt.elements().iter().all(|e| e.backdrop_blur==0.));
        rt.set_system_increased_contrast(false);
    }
}

#[test]
fn quality_switch_preserves_settings_and_reader_scroll() {
    for (scene,key) in [("settings-ai-openai-profiles","settings-scroll-模型服务"),
                        ("library-light","lib-reading-1-false")] {
        let mut rt=window(scene,(1280.,680.),1.5);
        rt.wheel(1120.,420.,-128.);
        for _ in 0..25 { rt.frame(0.03); }
        let initial=rt.scroll_offset_f64(key).unwrap().1;
        assert!(initial>20.,"{key} {initial}");
        for q in [Balanced,Low,Disabled,High] {
            rt.state.nav.glass_quality=q;
            rt.invalidate();
            rt.frame(0.05);
            let current=rt.scroll_offset_f64(key).unwrap().1;
            assert!((current-initial).abs()<1.,"{key} {q:?} {current} != {initial}");
        }
    }
}

#[test]
fn navigation_lens_moves_without_moving_hit_targets() {
    for scale in [1.,1.25,1.5,2.] {
        let mut rt=window("home-light",(1440.,900.),scale);
        let rect = |rt:&Runtime<AppState>, key:&str| rt.presented(key).unwrap().0;
        let start=rect(&rt,"nav-selection");
        let home=rect(&rt,"nav-概览");
        let library=rect(&rt,"nav-笔记库");
        for i in 0..4 { assert!((start[i]-home[i]).abs()<=1.,"{start:?} {home:?}"); }
        rt.state.nav.reduce_motion=false;
        rt.invalidate();
        rt.frame(0.);
        rt.click("nav-笔记库");
        rt.frame(0.016);
        rt.frame(0.052);
        let mid=rect(&rt,"nav-selection");
        assert!(mid[1]>start[1] && mid[1]<library[1],"{start:?} -> {mid:?} -> {library:?}");
        assert_eq!(rect(&rt,"nav-笔记库"),library);
        rt.click("nav-新建提炼");
        assert_eq!(rt.state.nav.route,crate::state::Route::Create);
        rt.state.nav.reduce_motion=true;
        rt.invalidate();
        rt.frame(0.);
        rt.click("nav-概览");
        rt.frame(0.);
        assert_eq!(rect(&rt,"nav-selection"),start);
        rt.click("nav-settings");
        rt.frame(0.);
        assert_eq!(rect(&rt,"nav-selection"),rect(&rt,"nav-settings"));
    }
}

#[test]
fn segmented_thumb_is_independent_of_label_geometry() {
    let mut rt=window("settings-appearance",(1440.,900.),1.);
    rt.state.nav.reduce_motion=false;
    rt.invalidate();
    rt.frame(0.);
    let thumb=|r:&Runtime<AppState>|r.presented("appearance-glass-thumb").unwrap().0;
    let start=thumb(&rt);
    let dst=rt.presented("appearance-glass-2").unwrap().0;
    rt.click("appearance-glass-2");
    rt.frame(0.015);
    rt.frame(0.055);
    let mid=thumb(&rt);
    assert!(mid[0]>start[0] && mid[0]<dst[0],"{start:?} {mid:?} {dst:?}");
    for _ in 0..20 {rt.frame(0.025);}
    assert_eq!(dst,rt.presented("appearance-glass-2").unwrap().0);
    assert_eq!(thumb(&rt),dst);
}

#[test]
fn glass_track_ends_at_the_last_tab_in_wide_and_narrow_windows() {
    for size in [(860.,560.), (1440.,900.), (1920.,1080.)] {
        let rt = window("settings-appearance", size, 1.);
        let [x, _, width, _] = rt.presented("appearance-glass").unwrap().0;
        let [first, ..] = rt.presented("appearance-glass-0").unwrap().0;
        let [last, _, w, _] = rt.presented("appearance-glass-4").unwrap().0;
        assert_eq!(first - x, 3.);
        assert_eq!(x + width - last - w, 3.);
    }
}

#[test]
fn resume_uses_open_history_and_preserves_the_current_reading_position() {
    let mut rt = window("home-light", (1440.,900.), 1.);
    let [_, y, _, h] = rt.presented("home-resume").unwrap().0;
    assert!(y > 450. && y + h <= 900.);
    rt.state.library.selected_markdown = Some("阅读位置测试。".repeat(1200));
    rt.state.library.reader_fraction = 0.42;
    rt.click("home-resume-open");
    assert_eq!(rt.state.nav.route, crate::state::Route::Library);
    assert_eq!(rt.state.library.selected_id, Some(1));
    rt.frame(0.1);
    assert!(rt.scroll_offset_f64("lib-reading-1-false").unwrap().1 > 0.);
    assert!((rt.state.library.reader_fraction - 0.42).abs() < 0.01);

    let mut rt = window("home-light", (1440.,900.), 1.);
    rt.state.home.as_mut().unwrap().recent_notes[0].last_opened_at = None;
    rt.state.library.entries[0].last_opened_at = None;
    rt.invalidate();
    rt.frame(0.);
    assert!(rt.find("home-resume").is_none());
    rt.state.library.entries[2].last_opened_at = Some("2026-12-23 09:00".into());
    rt.invalidate();
    rt.frame(0.);
    rt.click("home-resume-open");
    assert_eq!(rt.state.library.selected_id, Some(3));
}
