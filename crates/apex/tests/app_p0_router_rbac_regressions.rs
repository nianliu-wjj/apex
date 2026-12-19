//! P0 regression tests for `RouterV2::begin_navigation` O(1) generation & `RbacRouter` dual mode.

use apex::app::{RbacMode, RbacRoute, RbacRouter, RouteRecord, RouterV2};

#[test]
fn router_v2_begin_navigation_scales_in_o1_and_rbac_router_honors_backend_mode() {
    let mut router = RouterV2::new(vec![RouteRecord::new("/", "Home")], "/");
    let mut last_gen = 0;
    for _ in 0..2000 {
        let tok = router.begin_navigation();
        assert!(tok.generation() > last_gen);
        last_gen = tok.generation();
    }
    assert!(last_gen >= 2001);

    let mut rbac = RbacRouter::new(RbacMode::FrontendStatic);
    assert_eq!(rbac.mode(), RbacMode::FrontendStatic);
    rbac.register_route(RbacRoute::new("/static", "Static", vec![]));
    rbac.sync_backend_routes(vec![RbacRoute::new("/dynamic-only", "Dynamic", vec![])]);
    assert_eq!(rbac.generate_menu(&[])[0].path(), "/static");

    rbac.set_mode(RbacMode::BackendDynamic);
    assert_eq!(rbac.mode(), RbacMode::BackendDynamic);
    assert_eq!(rbac.generate_menu(&[])[0].path(), "/dynamic-only");
}
