    // Hidden probe tests for task t1 (engine key). Inserted right after `mod tests {` in
    // crates/wts-drive/src/truck.rs by `agent-eval grade`; the runner never sees them.
    mod probe_hidden {
        use super::*;

        const TICK: f32 = crate::wheels::DT;

        fn idle_truck() -> (Truck, CollisionView) {
            let view = flat_view();
            let mut truck = Truck::new(sample_spec(), Tuning::default(), [2000.0, 0.02, 2500.0], [0.0, -1.0]);
            for _ in 0..120 {
                truck.tick(Controls::default(), &view);
            }
            (truck, view)
        }

        fn run(truck: &mut Truck, view: &CollisionView, ticks: usize, throttle: f32) -> TruckState {
            let mut s = TruckState::default();
            for _ in 0..ticks {
                s = truck.tick(Controls { throttle, ..Controls::default() }, view);
            }
            s
        }

        #[test]
        fn probe_off_runs_down_then_cranks_and_catches() {
            let (mut truck, view) = idle_truck();
            assert!(truck.engine_running());
            truck.set_engine(false);
            let s = run(&mut truck, &view, 600, 1.0);
            assert!(!truck.engine_running() && s.rpm < 1.0, "off with a pedal down: rpm {}", s.rpm);
            assert!(!truck.cranking());
            truck.set_engine(true);
            assert!(truck.cranking());
            let s = run(&mut truck, &view, 30, 0.0);
            assert!(truck.cranking() && s.rpm > 50.0 && s.rpm < 400.0, "cranking rpm {}", s.rpm);
            let s = run(&mut truck, &view, 240, 0.0);
            assert!(truck.engine_running() && s.rpm > 500.0, "caught: rpm {}", s.rpm);
        }

        #[test]
        fn probe_on_while_running_changes_nothing() {
            let (mut truck, view) = idle_truck();
            truck.set_engine(true);
            assert!(!truck.cranking() && truck.engine_running());
            let s = run(&mut truck, &view, 60, 0.0);
            assert!(truck.engine_running() && s.rpm > 500.0, "rpm {}", s.rpm);
        }

        #[test]
        fn probe_off_never_restarts_by_itself() {
            let (mut truck, view) = idle_truck();
            truck.set_engine(false);
            let s = run(&mut truck, &view, 1200, 0.0);
            assert!(!truck.engine_running() && !truck.cranking() && s.rpm < 1.0, "rpm {}", s.rpm);
        }

        #[test]
        fn probe_off_throttle_does_not_move_the_truck() {
            let (mut truck, view) = idle_truck();
            truck.set_engine(false);
            run(&mut truck, &view, 120, 0.0);
            let s = run(&mut truck, &view, 600, 1.0);
            assert!(s.speed.abs() < 0.05, "speed {} with the engine off", s.speed);
        }

        #[test]
        fn probe_crank_lasts_crank_seconds() {
            assert!((CRANK_SECONDS - 1.2).abs() < 1e-6, "CRANK_SECONDS {}", CRANK_SECONDS);
            let (mut truck, view) = idle_truck();
            truck.set_engine(false);
            run(&mut truck, &view, 600, 0.0);
            truck.set_engine(true);
            let mut ticks = 0;
            while truck.cranking() && ticks < 1000 {
                truck.tick(Controls::default(), &view);
                ticks += 1;
            }
            let secs = ticks as f32 * TICK;
            assert!((secs - CRANK_SECONDS).abs() <= 3.0 * TICK, "cranked {secs} s");
            assert!(truck.engine_running());
        }

        #[test]
        fn probe_second_press_during_crank_does_not_restart_it() {
            let (mut truck, view) = idle_truck();
            truck.set_engine(false);
            run(&mut truck, &view, 600, 0.0);
            truck.set_engine(true);
            run(&mut truck, &view, 30, 0.0);
            truck.set_engine(true);
            let mut ticks = 30;
            while truck.cranking() && ticks < 1000 {
                truck.tick(Controls::default(), &view);
                ticks += 1;
            }
            let secs = ticks as f32 * TICK;
            assert!((secs - CRANK_SECONDS).abs() <= 3.0 * TICK, "cranked {secs} s in all");
        }

        #[test]
        fn probe_off_twice_then_on() {
            let (mut truck, view) = idle_truck();
            truck.set_engine(false);
            truck.set_engine(false);
            run(&mut truck, &view, 600, 0.0);
            truck.set_engine(true);
            assert!(truck.cranking());
            let s = run(&mut truck, &view, 300, 0.0);
            assert!(truck.engine_running() && s.rpm > 500.0, "rpm {}", s.rpm);
        }
    }

