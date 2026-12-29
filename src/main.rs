#![forbid(unsafe_code)]

mod app;
mod ui;

use hk::hn::Feed;
use hk::state::{APP_ID, State};
use rune::prefs::Prefs;
use rune::{App, AppSpec, ImageCache, Titlebar};

const TITLEBAR_H: f32 = 40.0;

fn main() {
    let spec = AppSpec {
        min_size: Some((720.0, 520.0)),
        setup: Some(|state: &mut State, waker| {
            state.preview_req.set_waker(waker.clone());
            state.writes.set_waker(waker.clone());
            state.image_cache = Some(ImageCache::new(waker.clone()));
            state.waker = Some(waker);
        }),
        poll: Some(app::poll),
        on_key: Some(app::on_key),
        ..AppSpec::new("HK", (1280.0, 820.0), || unreachable!(), app::view)
    };
    let app = App::new(spec).titlebar(Titlebar::new(TITLEBAR_H).own_frame(true));
    let handle = app.handle();
    app.init(|| State::from_prefs(Prefs::open(APP_ID)))
        .on_ready(move |_| {
            handle.update(|state, tx| {
                tx.instant();
                state.load_feed(Feed::Top, false);
                state.check_for_updates();
            })
        })
        .run();
}
