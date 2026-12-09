use std::time::Duration;

use chromiumoxide::Page;
use chromiumoxide::cdp::browser_protocol::input::{
    DispatchMouseEventParams, DispatchMouseEventType, MouseButton,
};
use rand::Rng;

use super::{BoundingBox, Point, element_box};

const STEP_INTERVAL_US: f64 = 8000.0;
const CLICK_DOWN_MIN_MS: u64 = 40;
const CLICK_DOWN_MAX_MS: u64 = 120;
const FITTS_A_MS: f64 = 50.0;
const FITTS_B_MS: f64 = 150.0;
const MIN_MOVE_MS: f64 = 80.0;
const MAX_MOVE_MS: f64 = 900.0;

fn cubic_bezier(p0: Point, p1: Point, p2: Point, p3: Point, t: f64) -> Point {
    let u = 1.0 - t;
    let uu = u * u;
    let tt = t * t;
    Point {
        x: uu * u * p0.x + 3.0 * uu * t * p1.x + 3.0 * u * tt * p2.x + tt * t * p3.x,
        y: uu * u * p0.y + 3.0 * uu * t * p1.y + 3.0 * u * tt * p2.y + tt * t * p3.y,
    }
}

fn ease_out_quad(t: f64) -> f64 {
    1.0 - (1.0 - t) * (1.0 - t)
}

struct MovePlan {
    path: Vec<Point>,
    delays_us: Vec<u64>,
    hold_ms: u64,
}

fn fitts_duration_ms(distance: f64, target_width: f64) -> f64 {
    let w = target_width.max(1.0);
    let id = (2.0 * distance / w + 1.0).log2();
    (FITTS_A_MS + FITTS_B_MS * id).clamp(MIN_MOVE_MS, MAX_MOVE_MS)
}

fn plan_move(from: Point, to: Point, target_width: f64) -> MovePlan {
    let mut rng = rand::rng();
    let dx = to.x - from.x;
    let dy = to.y - from.y;
    let distance = dx.hypot(dy);
    let duration_ms = fitts_duration_ms(distance, target_width);
    let jittered = duration_ms * rng.random_range(0.85..1.15);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "jittered is clamped positive; value fits u32"
    )]
    let steps = ((jittered * 1000.0 / STEP_INTERVAL_US) as u32).clamp(12, 60);
    let cp1 = Point {
        x: from.x + dx * rng.random_range(0.1..0.4) + rng.random_range(-30.0..30.0),
        y: from.y + dy * rng.random_range(0.0..0.6) + rng.random_range(-30.0..30.0),
    };
    let cp2 = Point {
        x: from.x + dx * rng.random_range(0.6..0.9) + rng.random_range(-20.0..20.0),
        y: from.y + dy * rng.random_range(0.4..1.0) + rng.random_range(-20.0..20.0),
    };
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "jittered is positive; microsecond value fits u64"
    )]
    let per_step_us = (jittered * 1000.0 / f64::from(steps)) as u64;
    let mut path = Vec::with_capacity(steps as usize + 1);
    let mut delays_us = Vec::with_capacity(steps as usize + 1);
    for i in 0..=steps {
        let t = ease_out_quad(f64::from(i) / f64::from(steps));
        let mut pt = cubic_bezier(from, cp1, cp2, to, t);
        if i > 0 && i < steps {
            pt.x += rng.random_range(-0.5..0.5);
            pt.y += rng.random_range(-0.5..0.5);
        }
        path.push(pt);
        let jitter = rng.random_range(0.7..1.3);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss,
            reason = "per_step_us is small; product is positive"
        )]
        delays_us.push((per_step_us as f64 * jitter) as u64);
    }
    let hold_ms = rng.random_range(CLICK_DOWN_MIN_MS..=CLICK_DOWN_MAX_MS);
    MovePlan {
        path,
        delays_us,
        hold_ms,
    }
}

async fn execute_move(page: &Page, plan: &MovePlan) {
    for (pt, &delay) in plan.path.iter().zip(plan.delays_us.iter()) {
        let cmd = DispatchMouseEventParams::new(DispatchMouseEventType::MouseMoved, pt.x, pt.y);
        let _ = page.execute(cmd).await;
        tokio::time::sleep(Duration::from_micros(delay)).await;
    }
}

async fn press_click(page: &Page, pt: Point, hold_ms: u64) {
    let mut down = DispatchMouseEventParams::new(DispatchMouseEventType::MousePressed, pt.x, pt.y);
    down.button = Some(MouseButton::Left);
    down.click_count = Some(1);
    let _ = page.execute(down).await;

    tokio::time::sleep(Duration::from_millis(hold_ms)).await;

    let mut up = DispatchMouseEventParams::new(DispatchMouseEventType::MouseReleased, pt.x, pt.y);
    up.button = Some(MouseButton::Left);
    up.click_count = Some(1);
    let _ = page.execute(up).await;
}

fn pick_target(bbox: &BoundingBox) -> Point {
    let mut rng = rand::rng();
    bbox.random_point(&mut rng)
}

pub async fn click(page: &Page, selector: &str, cursor: &mut Point) {
    let Some(bbox) = element_box(page, selector).await else {
        return;
    };
    let target = pick_target(&bbox);
    let plan = plan_move(*cursor, target, bbox.width);
    execute_move(page, &plan).await;
    press_click(page, target, plan.hold_ms).await;
    *cursor = target;
}

pub async fn click_box(page: &Page, bbox: &BoundingBox, cursor: &mut Point) {
    let target = pick_target(bbox);
    let plan = plan_move(*cursor, target, bbox.width);
    execute_move(page, &plan).await;
    press_click(page, target, plan.hold_ms).await;
    *cursor = target;
}

pub fn initial_cursor(vw: f64, vh: f64) -> Point {
    let mut rng = rand::rng();
    Point {
        x: rng.random_range(vw * 0.3..vw * 0.7),
        y: rng.random_range(vh * 0.3..vh * 0.7),
    }
}
