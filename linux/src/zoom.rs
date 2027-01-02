//! A picture one can look at from near: two fingers, the wheel with Ctrl, or a double click.

use adw::prelude::*;
use adw::subclass::prelude::*;
use gtk::{gdk, glib, graphene, gsk};
use std::cell::{Cell, RefCell};

const NEAREST: f64 = 12.;
/// What a double click does.
const NEAR: f64 = 2.5;

/// How near, and how far the middle of the picture lies from the middle of the widget.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    zoom: f64,
    x: f64,
    y: f64,
}

impl Default for Place {
    fn default() -> Self {
        Self { zoom: 1., x: 0., y: 0. }
    }
}

impl Place {
    /// Comes to `zoom` while the point `at`, seen from the middle, stays where it is.
    fn near(self, zoom: f64, at: (f64, f64)) -> Self {
        let zoom = zoom.clamp(1., NEAREST);
        let by = zoom / self.zoom;
        Self { zoom, x: at.0 - (at.0 - self.x) * by, y: at.1 - (at.1 - self.y) * by }
    }

    /// No further than the edges of the picture, which is `shown` large without any zoom.
    fn within(self, shown: (f64, f64), room: (f64, f64)) -> Self {
        let most = |shown: f64, room: f64| ((shown * self.zoom - room) / 2.).max(0.);
        let (x, y) = (most(shown.0, room.0), most(shown.1, room.1));
        Self { zoom: self.zoom, x: self.x.clamp(-x, x), y: self.y.clamp(-y, y) }
    }
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Zoom {
        pub picture: RefCell<Option<gdk::Texture>>,
        pub(super) place: Cell<Place>,
        pub moving: RefCell<Option<adw::TimedAnimation>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Zoom {
        const NAME: &'static str = "LeporelloZoom";
        type Type = super::Zoom;
        type ParentType = gtk::Widget;

        fn class_init(class: &mut Self::Class) {
            class.set_accessible_role(gtk::AccessibleRole::Img);
        }
    }

    impl ObjectImpl for Zoom {
        fn constructed(&self) {
            self.parent_constructed();
            self.obj().set_overflow(gtk::Overflow::Hidden);
            self.obj().listen();
        }
    }

    impl WidgetImpl for Zoom {
        fn size_allocate(&self, width: i32, height: i32, baseline: i32) {
            self.parent_size_allocate(width, height, baseline);
            self.obj().put(self.place.get());
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let obj = self.obj();
            let Some(picture) = &*self.picture.borrow() else { return };
            let (place, (w, h)) = (self.place.get(), obj.shown());
            let (w, h) = (w * place.zoom, h * place.zoom);
            let area = graphene::Rect::new(((obj.width() as f64 - w) / 2. + place.x) as f32, ((obj.height() as f64 - h) / 2. + place.y) as f32, w as f32, h as f32);
            snapshot.append_scaled_texture(picture, if w < picture.width() as f64 { gsk::ScalingFilter::Trilinear } else { gsk::ScalingFilter::Linear }, &area);
        }
    }
}

glib::wrapper! {
    pub struct Zoom(ObjectSubclass<imp::Zoom>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Zoom {
    pub fn new() -> Self {
        glib::Object::builder().property("hexpand", true).property("vexpand", true).build()
    }

    /// Another picture, seen as a whole again.
    pub fn set_picture(&self, picture: Option<gdk::Texture>, words: &str) {
        self.update_property(&[gtk::accessible::Property::Label(words)]);
        self.imp().picture.replace(picture);
        self.rest();
        self.put(Place::default());
    }

    /// Nearer or further in one step, as with a key. Zero shows the whole picture.
    pub fn step(&self, by: f64) {
        let zoom = self.imp().place.get().zoom;
        self.glide(if by == 0. { 1. } else { zoom * 1.5f64.powf(by) }, (0., 0.));
    }

    /// The size without any zoom: all of it, but never larger than it is.
    fn shown(&self) -> (f64, f64) {
        let Some((w, h)) = self.imp().picture.borrow().as_ref().map(|p| (p.width() as f64, p.height() as f64)) else { return (0., 0.) };
        let fit = (self.width() as f64 / w).min(self.height() as f64 / h).min(1.);
        (w * fit, h * fit)
    }

    fn put(&self, place: Place) {
        let place = place.within(self.shown(), (self.width() as f64, self.height() as f64));
        self.imp().place.set(place);
        self.set_cursor_from_name((place.zoom > 1.).then_some("grab"));
        self.queue_draw();
    }

    fn rest(&self) {
        if let Some(moving) = self.imp().moving.take() {
            moving.pause();
        }
    }

    fn glide(&self, zoom: f64, at: (f64, f64)) {
        self.rest();
        let from = self.imp().place.get();
        let target = adw::CallbackAnimationTarget::new(glib::clone!(#[weak(rename_to = all)] self, move |zoom| all.put(from.near(zoom, at))));
        let moving = adw::TimedAnimation::new(self, from.zoom, zoom.clamp(1., NEAREST), 200, target);
        moving.play();
        self.imp().moving.replace(Some(moving));
    }

    fn from_middle(&self, x: f64, y: f64) -> (f64, f64) {
        (x - self.width() as f64 / 2., y - self.height() as f64 / 2.)
    }

    fn listen(&self) {
        let place = |all: &Self| all.imp().place.get();
        // Two fingers on a touchpad or a screen; moving them moves the picture too.
        let (pinch, begun) = (gtk::GestureZoom::new(), std::rc::Rc::new(Cell::new((Place::default(), (0., 0.)))));
        pinch.connect_begin(glib::clone!(#[weak(rename_to = all)] self, #[strong] begun, move |pinch, _| {
            all.rest();
            let (x, y) = pinch.bounding_box_center().unwrap_or((all.width() as f64 / 2., all.height() as f64 / 2.));
            begun.set((place(&all), all.from_middle(x, y)));
            pinch.set_state(gtk::EventSequenceState::Claimed);
        }));
        pinch.connect_scale_changed(glib::clone!(#[weak(rename_to = all)] self, #[strong] begun, move |pinch, scale| {
            let (from, at) = begun.get();
            let mut to = from.near(from.zoom * scale, at);
            if let Some((x, y)) = pinch.bounding_box_center() {
                let now = all.from_middle(x, y);
                (to.x, to.y) = (to.x + now.0 - at.0, to.y + now.1 - at.1);
            }
            all.put(to);
        }));
        self.add_controller(pinch);

        let pointer = std::rc::Rc::new(Cell::new((0., 0.)));
        let over = gtk::EventControllerMotion::new();
        over.connect_motion(glib::clone!(#[strong] pointer, move |_, x, y| pointer.set((x, y))));
        self.add_controller(over);
        let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::BOTH_AXES);
        scroll.connect_scroll(glib::clone!(#[weak(rename_to = all)] self, #[upgrade_or] glib::Propagation::Proceed, move |scroll, dx, dy| {
            let (now, wheel) = (place(&all), scroll.unit() == gdk::ScrollUnit::Wheel);
            if scroll.current_event_state().contains(gdk::ModifierType::CONTROL_MASK) {
                all.rest();
                let (x, y) = pointer.get();
                all.put(now.near(now.zoom * (-dy * if wheel { 0.2 } else { 0.01 }).exp(), all.from_middle(x, y)));
            } else if now.zoom > 1. {
                all.rest();
                let far = if wheel { 60. } else { 2.5 };
                all.put(Place { x: now.x - dx * far, y: now.y - dy * far, ..now });
            } else {
                return glib::Propagation::Proceed;
            }
            glib::Propagation::Stop
        }));
        self.add_controller(scroll);

        let (drag, begun) = (gtk::GestureDrag::new(), std::rc::Rc::new(Cell::new(Place::default())));
        drag.connect_drag_begin(glib::clone!(#[weak(rename_to = all)] self, #[strong] begun, move |_, _, _| begun.set(place(&all))));
        drag.connect_drag_update(glib::clone!(#[weak(rename_to = all)] self, move |_, x, y| {
            let from = begun.get();
            if from.zoom > 1. && place(&all).zoom == from.zoom {
                all.put(Place { x: from.x + x, y: from.y + y, ..from });
            }
        }));
        self.add_controller(drag);

        let click = gtk::GestureClick::new();
        click.connect_released(glib::clone!(#[weak(rename_to = all)] self, move |_, times, x, y| {
            if times == 2 {
                all.glide(if place(&all).zoom > 1. { 1. } else { NEAR }, all.from_middle(x, y));
            }
        }));
        self.add_controller(click);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_under_the_fingers_stays_there() {
        let (from, at) = (Place { zoom: 2., x: 30., y: -10. }, (100., 50.));
        let to = from.near(5., at);
        let under = |p: Place| ((at.0 - p.x) / p.zoom, (at.1 - p.y) / p.zoom);
        assert!((under(from).0 - under(to).0).abs() < 1e-9 && (under(from).1 - under(to).1).abs() < 1e-9);
        assert_eq!((from.near(0.1, at).zoom, from.near(99., at).zoom), (1., NEAREST));
    }

    #[test]
    fn the_picture_does_not_leave_the_window() {
        let lost = Place { zoom: 2., x: 9999., y: -9999. };
        assert_eq!(lost.within((400., 100.), (500., 300.)), Place { zoom: 2., x: 150., y: 0. });
        assert_eq!(Place { x: 40., ..Place::default() }.within((400., 100.), (500., 300.)), Place::default());
    }
}
