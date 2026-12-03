# apex-macros

通用 Rust 过程宏库：包含**可独立改名复用到任意 Rust 项目**的 Bean 访问器、构造器、Builder、JSR 303 风格数据校验与业务模板宏，以及默认 `ui` feature 下的 Apex 声明式 UI 模板宏（`view!`、`style!`、`#[component]`、`Props`）。

## 模块职责

### 1. 通用业务与模型宏（无框架绑定，外部项目可 `default-features = false` 直接复用）

| 宏 | 类型 | 生成能力 |
| --- | --- | --- |
| `Getter` | derive | 非 `bool` 字段 `field(&self) -> &T`；`bool` 字段 `is_field(&self) -> bool`（已有 `is_` 前缀不重复） |
| `Setter` | derive | `set_field(&mut self, value: T)` |
| `ToString` | derive | `core::fmt::Display`（格式 `Type { field: val }`），自动获得 `to_string()` |
| `NoArgsConstructor` | derive | 无参 `new() -> Self`（要求字段实现 `Default`） |
| `AllArgsConstructor` | derive | 全参 `with_all(...) -> Self` |
| `Bean` | derive | `Getter` + `Setter` + `ToString` |
| `Constructors` | derive | `NoArgsConstructor` + `AllArgsConstructor` |
| `Data` | derive | `Bean` + `Constructors` |
| `Builder` | derive | `TypeBuilder`、链式设置、`build() -> Result<Type, TypeBuilderError>` |
| `Validate` | derive | `validate(&self) -> Result<(), TypeValidationError>`，收集全部违规不短路 |
| `#[business_template]` | attribute | 生成 `validate -> before -> process -> after/on_error -> finalize` 固定生命周期管道 |

字段属性同时支持 `#[apex(...)]` 与通用别名 `#[field(...)]`（`skip`、`rename = "..."`、`default`）。
`#[business_template]` 支持 `logger = my_log` 和 `target = "..."` 参数，可在其他项目中替换为任意兼容的日志 crate 名称。

### 2. UI 模板宏（`ui` feature，默认启用）

- `view!` / `style!` / `#[component]` / `#[derive(Props)]`：将声明式 UI 语法在编译期降级为强类型的保留元素树与样式赋值。

## 快速使用

```rust
use apex_macros::{Builder, Data, Validate, business_template};

#[derive(Data, Builder, Validate, Debug)]
struct CreateUser {
    #[validate(not_null, not_empty)]
    name: Option<String>,
    #[validate(is_enum = ["user", "admin"])]
    role: String,
    #[validate(date_format = "%Y-%m-%d")]
    birthday: String,
    #[field(default)]
    active: bool,
    #[field(skip)]
    #[field(default)]
    secret: String,
}

struct UserService;

#[business_template(
    input = CreateUser,
    output = String,
    error = String,
    method = "create",
    log = true,
    logger = apex_log,
    target = "user.service"
)]
impl UserService {
    fn validate(&self, input: &CreateUser) -> Result<(), String> {
        input.validate().map_err(|err| err.to_string())
    }
    pub fn process(&self, input: &CreateUser) -> Result<String, String> {
        Ok(format!("created {}", input.role()))
    }
}
```

## 实际效果

- 零运行时依赖：Bean/Builder/Validate 生成代码只依赖 `core` / `std`，真实日历与闰年日期校验（`%Y-%m-%d`、`%Y/%m/%d`、`%Y%m%d`、`%Y-%m-%d %H:%M:%S`、`%Y-%m-%dT%H:%M:%S`）内联生成。
- 所有生成的公开项自动携带 `#[doc]`，兼容下游 `#![deny(missing_docs)]`。
- 错误全部通过 `syn::Error::new_spanned` 精确定位到源码 span，不 panic。

## 测试验证

```sh
cargo test -p apex-macros
cargo test -p apex-macros --no-default-features
cargo clippy -p apex-macros --all-targets -- -D warnings
```
