//! Integration tests for pure-safe ABI-versioned state-preserving HotSwap coordinator
//! (`apex::runtime::HotSwapCoordinator`, zero `unsafe`).

use apex::components::Element;
use apex::runtime::{HotSwapAbi, HotSwapCoordinator, HotSwapError, HotSwapModule};

struct CounterModule {
    id: String,
    abi: HotSwapAbi,
    count: u64,
    fail_restore: bool,
}

impl HotSwapModule for CounterModule {
    fn id(&self) -> &str {
        &self.id
    }

    fn abi(&self) -> HotSwapAbi {
        self.abi
    }

    fn capture_state(&self) -> Vec<u8> {
        self.count.to_le_bytes().to_vec()
    }

    fn restore_state(&mut self, bytes: &[u8]) -> Result<(), String> {
        if self.fail_restore {
            return Err("simulated corrupt state migration".to_owned());
        }
        if bytes.len() != 8 {
            return Err("invalid state length".to_owned());
        }
        let mut buf = [0u8; 8];
        buf.copy_from_slice(bytes);
        self.count = u64::from_le_bytes(buf);
        Ok(())
    }

    fn render_view(&self) -> Element {
        Element::text(format!("{}:{}", self.id, self.count))
    }
}

#[test]
fn hotswap_preserves_state_checks_abi_and_rolls_back_atomically_on_failure()
-> Result<(), Box<dyn std::error::Error>> {
    let abi_v1 = HotSwapAbi::with_all(1, 0, 0xA1B2_C3D4);
    let abi_v1_1 = HotSwapAbi::with_all(1, 1, 0xA1B2_C3D4);
    let abi_v2 = HotSwapAbi::with_all(2, 0, 0xA1B2_C3D4);

    let initial = CounterModule {
        id: "counter-v1".to_owned(),
        abi: abi_v1,
        count: 42,
        fail_restore: false,
    };
    let mut coord = HotSwapCoordinator::new(abi_v1, Box::new(initial))?;
    assert_eq!(coord.generation(), 1);
    assert_eq!(coord.active_id(), "counter-v1");

    // 1. Compatible minor upgrade transfers live state (`count == 42`) cleanly!
    let v1_1 = CounterModule {
        id: "counter-v1.1".to_owned(),
        abi: abi_v1_1,
        count: 0,
        fail_restore: false,
    };
    let rec = coord.swap(Box::new(v1_1))?;
    assert_eq!(*rec.generation(), 2);
    assert!(!rec.is_rolled_back());
    assert_eq!(coord.active_id(), "counter-v1.1");
    assert_eq!(coord.active_state_snapshot(), 42u64.to_le_bytes().to_vec());

    // 2. Incompatible major ABI is rejected before touching live module.
    let bad_abi = CounterModule {
        id: "counter-v2".to_owned(),
        abi: abi_v2,
        count: 0,
        fail_restore: false,
    };
    assert!(matches!(
        coord.swap(Box::new(bad_abi)),
        Err(HotSwapError::AbiMismatch { .. })
    ));
    assert_eq!(coord.active_id(), "counter-v1.1");

    // 3. Failing restore rolls back atomically — live module & state stay intact!
    let broken = CounterModule {
        id: "counter-broken".to_owned(),
        abi: abi_v1_1,
        count: 0,
        fail_restore: true,
    };
    assert!(matches!(
        coord.swap(Box::new(broken)),
        Err(HotSwapError::StateDecodeFailed(_))
    ));
    assert_eq!(coord.active_id(), "counter-v1.1");
    assert_eq!(coord.active_state_snapshot(), 42u64.to_le_bytes().to_vec());
    let _view = coord.render_active();
    assert_eq!(coord.history().len(), 3);
    assert_eq!(coord.history()[2].module_id(), "counter-broken");
    assert!(coord.history()[2].is_rolled_back());
    assert_eq!(*coord.history()[2].abi(), abi_v1_1);
    Ok(())
}

#[test]
fn initialization_rejects_major_schema_and_minor_incompatibility() {
    let expected = HotSwapAbi::with_all(1, 2, 7);
    for actual in [
        HotSwapAbi::with_all(2, 2, 7),
        HotSwapAbi::with_all(1, 2, 8),
        HotSwapAbi::with_all(1, 1, 7),
    ] {
        let module = CounterModule {
            id: String::from("bad"),
            abi: actual,
            count: 0,
            fail_restore: false,
        };
        assert!(matches!(
            HotSwapCoordinator::new(expected, Box::new(module)),
            Err(HotSwapError::AbiMismatch { .. })
        ));
    }
}
