//! Integration tests for `#[business_template(...)]` lifecycle hooks and `apex-log` integration.

use std::cell::RefCell;
use std::sync::Arc;

use apex::log::{Config, Level, Sink, TestSink, with_scoped_sink};
use apex_macros::business_template;

struct OrderService {
    steps: RefCell<Vec<&'static str>>,
    fail_validate: bool,
    fail_process: bool,
}

#[derive(Debug, PartialEq, Eq)]
struct CreateOrder {
    amount: u32,
}

#[derive(Debug, PartialEq, Eq)]
struct Order {
    id: u32,
}

#[derive(Debug, PartialEq, Eq)]
enum OrderError {
    Invalid,
    Processing,
}

#[business_template(input = CreateOrder, output = Order, error = OrderError, log = true)]
impl OrderService {
    fn validate(&self, _input: &CreateOrder) -> Result<(), OrderError> {
        self.steps.borrow_mut().push("validate");
        if self.fail_validate {
            return Err(OrderError::Invalid);
        }
        Ok(())
    }

    fn before(&self, _input: &CreateOrder) -> Result<(), OrderError> {
        self.steps.borrow_mut().push("before");
        Ok(())
    }

    pub fn process(&self, input: &CreateOrder) -> Result<Order, OrderError> {
        self.steps.borrow_mut().push("process");
        if self.fail_process {
            return Err(OrderError::Processing);
        }
        Ok(Order {
            id: input.amount * 10,
        })
    }

    fn after(&self, _input: &CreateOrder, _output: &Order) {
        self.steps.borrow_mut().push("after");
    }

    fn on_error(&self, _input: &CreateOrder, _error: &OrderError) {
        self.steps.borrow_mut().push("on_error");
    }

    fn finalize(&self, _input: &CreateOrder) {
        self.steps.borrow_mut().push("finalize");
    }
}

struct MinimalService;

#[business_template(input = u32, output = u32, error = (), method = "run_job")]
impl MinimalService {
    fn process(&self, input: &u32) -> Result<u32, ()> {
        Ok(*input + 1)
    }
}

#[test]
fn success_path_executes_hooks_in_order_and_emits_apex_log() {
    let sink = Arc::new(TestSink::new());
    let cfg = Config::new().with_level(Level::Debug);
    let service = OrderService {
        steps: RefCell::new(Vec::new()),
        fail_validate: false,
        fail_process: false,
    };

    let out = with_scoped_sink(cfg, Arc::clone(&sink) as Arc<dyn Sink>, || {
        service.execute(&CreateOrder { amount: 5 })
    });

    assert_eq!(out, Ok(Order { id: 50 }));
    assert_eq!(
        *service.steps.borrow(),
        vec!["validate", "before", "process", "after", "finalize"]
    );

    let events = sink.snapshot();
    assert!(
        events
            .iter()
            .any(|ev| ev.target() == "apex.template" && ev.message() == "business template start")
    );
    assert!(
        events.iter().any(
            |ev| ev.target() == "apex.template" && ev.message() == "business template finished"
        )
    );
}

#[test]
fn validate_failure_skips_before_process_after_but_runs_on_error_and_finalize() {
    let sink = Arc::new(TestSink::new());
    let cfg = Config::new().with_level(Level::Debug);
    let service = OrderService {
        steps: RefCell::new(Vec::new()),
        fail_validate: true,
        fail_process: false,
    };

    let out = with_scoped_sink(cfg, Arc::clone(&sink) as Arc<dyn Sink>, || {
        service.execute(&CreateOrder { amount: 1 })
    });

    assert_eq!(out, Err(OrderError::Invalid));
    assert_eq!(
        *service.steps.borrow(),
        vec!["validate", "on_error", "finalize"]
    );
    assert!(
        sink.snapshot()
            .iter()
            .any(|ev| ev.target() == "apex.template" && ev.level() == Level::Error)
    );
}

#[test]
fn minimal_service_generates_default_hooks_and_custom_method_name() {
    let service = MinimalService;
    assert_eq!(service.run_job(&41), Ok(42));
}
