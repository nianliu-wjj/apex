# apex-macros

零框架绑定的过程宏库：可独立复用的 Bean/Builder/校验/业务模板/反射元数据 derive，加上默认 `ui` feature 下的 Apex 声明式 UI 模板宏（`view!` / `style!` / `#[component]` / `Props`）。

## 模块作用

- **职责**：编译期消除样板。Bean 系列生成访问器、`Display`、构造器与 Builder；`Validate` 生成不短路的字段校验；`#[business_template]` 生成固定生命周期管道；`ReflectMeta` 生成运行时字段元数据与 TS/Python stub；UI 宏把声明式语法降级为强类型 `Element` 构造调用。
- **边界**：只做代码生成，不提供运行时。Bean/Builder/Validate 生成物只依赖 `core`/`std`，可用 `default-features = false` 在任意项目复用；UI 宏要求下游存在 `apex-runtime` 或 `apex-components`（经 `proc-macro-crate` 解析真实 crate 名，支持重命名），缺失时给出可操作错误。
- **被依赖面**：`apex-core`、`apex-layout`、`apex-reactive`、`apex-scene` 使用 `Getter`/`Setter`/`AllArgsConstructor`；`apex-components` 重导出 `__view`/`__style`/`component`/`Props`；`apex-runtime` 重导出最终用户入口。
- **依赖**：`syn`（full）、`quote`、`proc-macro2`、`proc-macro-crate`；`ui` feature 默认开启，控制 UI 宏模块是否编译。

## 已实现功能

### Bean / 构造器 / Builder（`bean.rs`）

| 宏 | 生成物 |
| --- | --- |
| `Getter` | 非 `bool` 字段 `field(&self) -> &T`；`bool` 字段 `is_field(&self) -> bool`（已有 `is_` 前缀不重复） |
| `Setter` | `set_field(&mut self, value: T)` |
| `ToString` | `core::fmt::Display`，格式 `Type { field: value }`，`skip` 隐藏，`rename` 作为标签 |
| `NoArgsConstructor` / `AllArgsConstructor` | `new() -> Self`（全字段 `Default`）/ `with_all(...) -> Self`（按声明顺序） |
| `Bean` / `Constructors` / `Data` | 上述宏的组合 |
| `Builder` | `{Name}Builder`、链式 `field(self, value) -> Self`、`build() -> Result<Name, {Name}BuilderError>`；`missing()` 返回缺失标签 |

- 字段属性同时识别 `#[apex(...)]` 与 `#[field(...)]`，支持 `skip`、`rename = "..."`、`default`。
- 编译期诊断：enum/元组/union 被拒绝；`Getter` 拒绝 `fmt`/`to_string` 字段名；`Builder` 拒绝 `build`/`default`；重复生成的方法名（如 `active` 与 `is_active`）被拒绝。
- Builder 中带 `default` 的字段可省略；`skip` 但无 `default` 的字段在 Builder 中仍必填（与 `ToString` 的隐藏语义不同）。

### 校验（`validate.rs`）

- 生成 `validate(&self) -> Result<(), {Name}ValidationError>`、`{Name}ValidationViolation { field, rule, message }`、`{Name}ValidationError { violations }`（含 `violations()`、`is_empty()`、`Display`、`std::error::Error`）。
- 规则：`not_null`（仅 `Option<T>`）、`not_empty`（`String`/`&str`/`Vec` 等，`Option` 内层仅在 `Some` 时检查）、`is_number`（字符串 `trim().parse::<f64>()` 且必须有限；数值原生类型直接通过）、`is_enum = ["a","b"]` / `is_enum = [1,2]`（字符串与整数不可混用，空列表被拒绝）、`date_format`。日期白名单为 `%Y-%m-%d`、`%Y/%m/%d`、`%Y%m%d`、`%Y-%m-%d %H:%M:%S`、`%Y-%m-%dT%H:%M:%S`，内联真实闰年判断（`__apex_valid_ymd`），不依赖 `chrono`。
- 收集全部违规后一次性返回，不短路；消息为中文（如“字段不能为空”）。

### 业务模板与反射（`template.rs` / `reflect.rs`）

- `#[business_template(input = T, output = U, error = E, method = "name", log = true, logger = my_log, target = "svc")]` 标注在固有 `impl` 上，生成入口方法（默认 `execute`），生命周期固定为 `validate -> before -> process -> after/on_error -> finalize`；未定义钩子自动补空实现。
- `log = true` 时通过 `logger` 路径（默认 `apex_log`）在开始/失败/结束三点发日志，`target` 默认 `"apex.template"`。编译期约束：仅固有 impl；钩子必须同步且首参 `&self`；必须存在 `process`；入口名不得与已有方法冲突。
- `#[derive(ReflectMeta)]`（仅具名结构体）生成 `{Name}ReflectMeta`，提供 `type_name()`、`fields() -> &[(&'static str, &'static str)]`，并在原类型上生成 `reflect_meta()`、`typescript_interface()`、`python_stub()`。

### UI 模板（`component.rs` / `view.rs` / `style.rs` / `syntax.rs` / `optimize.rs`，`ui` feature）

- `view!`（内部入口 `__view!`）支持 `Row`/`Column`/`Stack`/`Scroll`/`Text`/`Button`/`TextInput`、自定义 `{ expression }`、`if / else`、`for`（每个生成节点必须带 `key:`），嵌套上限 128 层；`Button` 需要 `on_click`，`TextInput` 需要 `value` 与 `on_change`。
- `style!`（内部入口 `__style!`）接受 `background`、`background_token`、`foreground`、`foreground_token`、`font_size`、`font_family`、`gap`、`padding`、`radius`、`clip`、`width`、`height` 共 12 个属性，生成 `move |el: Element| el.xxx(...)`；非样式属性与重复属性被拒绝。
- `#[component]` 把 `fn Name(cx: Cx<'_>) -> impl IntoView` 或 `fn Name(props: P, cx: Cx<'_>)` 转成返回 `Element` 的构造函数；`#[derive(Props)]` 生成 `impl Props for Type where Self: Clone + 'static`。

## 实现原理

```mermaid
flowchart LR
    A["view! { Column(padding: 8) { Text { \"hi\" } } }"] --> B["apex-components::view!"]
    B --> C["apex_macros::__view!(crate; ...)"]
    C --> D["syntax::with_crate 解析 crate 前缀"]
    D --> E["view::node 递归降级"]
    E --> F["optimize: 常量折叠 / 零值裁剪 / PatchFlags"]
    F --> G["Element::column([...]).padding(8.0)"]
```

1. **crate 路径注入**：`syntax::with_crate` 先读 `<crate>;` 前缀，之后所有生成路径相对该 crate，避免宏在两个 UI crate 间硬编码。`component.rs` 的 `ui_crate` 则用 `proc_macro_crate` 依次探测 `apex-runtime`、`apex-components` 并处理 `Itself`。

```rust
// crates/apex-macros/src/component.rs（节选）
for (package, own_crate) in [("apex-runtime", "apex_runtime"), ("apex-components", "apex_components")] {
    if let Ok(result) = crate_name(package) {
        let name = match result { FoundCrate::Itself => own_crate.to_owned(), FoundCrate::Name(n) => n };
        let alias = Ident::new(&name, span);
        return Ok(quote!(::#alias));
    }
}
```

2. **数值字面量统一为 `f32`**：`style!` 与 `view!` 的 setter 在编译期把无后缀整数改写成 `N.0`，让 `padding: 8` 匹配 `Element::padding(f32)`，而 `height: 50.5` 原样保留。

```rust
// crates/apex-macros/src/syntax.rs
if n.suffix().is_empty()
    && matches!(name.to_string().as_str(), "padding" | "gap" | "radius" | "font_size" | "width" | "height")
{
    let number = LitFloat::new(&format!("{}.0", n.base10_digits()), n.span());
    quote!(#number)
}
```

3. **条件常量折叠与零值裁剪**：`if true` / `if false` 在 `control()` 中直接选中分支；`is_prunable_noop_prop` 裁剪 `padding: 0` / `gap: 0` / `radius: 0`。`PatchFlags`（`STATIC/TEXT/PROPS/CHILDREN`）已定义并计算，但 `view.rs` 当前以 `_patch_flags` 丢弃，仅作后续节点复用优化的预留。

4. **Validate 内联日期校验器**：仅当出现 `date_format` 时才注入 `__apex_parse_digits` / `__apex_valid_ymd` / `__apex_valid_hms` / `__apex_valid_date_format`；闰年按 `(year % 4 == 0 && year % 100 != 0) || year % 400 == 0` 生成。

5. **业务模板的确定性管道**：生成的入口先 `validate().and_then(before)`，成功才 `process`；任一阶段返回 `Err` 都走 `on_error`，`finalize` 始终执行；`log = true` 只在开始/失败/结束三点打点，不记录每次转换。

## 使用方式

```rust
// 另需 apex-log 依赖供 #[business_template] 发日志。
use apex_macros::{Builder, Data, ReflectMeta, Validate, business_template};

#[derive(Data, Builder, Validate, ReflectMeta, Debug)]
struct CreateUser {
    #[validate(not_null, not_empty)]
    name: Option<String>,
    #[validate(is_enum = ["user", "admin"])]
    role: String,
    #[validate(is_number)]
    age: String,
    #[validate(date_format = "%Y-%m-%d")]
    birthday: String,
    #[field(default)]
    active: bool,
    #[field(skip)]
    #[field(default)]
    secret: String,
}

struct UserService;

#[business_template(input = CreateUser, output = String, error = String, method = "create", log = true)]
impl UserService {
    fn validate(&self, input: &CreateUser) -> Result<(), String> {
        input.validate().map_err(|err| err.to_string())
    }
    pub fn process(&self, input: &CreateUser) -> Result<String, String> {
        Ok(format!("created {}", input.role()))
    }
}

fn main() {
    let ok = CreateUser::builder()
        .name(Some(String::from("Ada")))
        .role(String::from("admin"))
        .age(String::from("36.5"))
        .birthday(String::from("2024-02-29"))
        .build()
        .expect("all required fields set");

    assert!(ok.validate().is_ok());
    assert_eq!(ok.name().as_deref(), Some("Ada"));
    assert_eq!(CreateUser::reflect_meta().fields().len(), 6);

    let err = CreateUser::builder().build().expect_err("missing required fields");
    assert_eq!(err.missing(), &["name", "role", "age", "birthday"]);
    assert_eq!(UserService.create(&ok), Ok(String::from("created admin")));
}

// UI 宏（需依赖 apex-components 或 apex-runtime）：
// let el = view! { Column(padding: 24, gap: 12) { Text { "Apex" } } };
```

## 测试与校验

```sh
cargo test -p apex-macros --all-targets
cargo test -p apex-macros --no-default-features
cargo clippy -p apex-macros --all-targets -- -D warnings
```

测试覆盖：`tests/bean.rs` + `tests/builder.rs`（skip/rename/default、`is_` 前缀、缺失字段排序）、`src/bean_tests.rs` + `src/tests.rs`（展开正确性、诊断、128 层嵌套）、`tests/validate.rs`（9 条违规并行收集、闰日、Option 语义）、`tests/business_template.rs`（钩子顺序与 `apex-log` 事件）、`tests/reflect_and_opt.rs`、`tests/workspace_no_pub_fields.rs`（全工作区禁止外部 `pub` 结构体字段）。

**已知限制**：`ReflectMeta` 仅支持具名结构体，类型映射只识别 `String`/`&str`/`bool`/`f32`/`f64`/8–64 位整数（`i128`/`u128` 落到 `unknown`/`object`）；`view!` 的 `PatchFlags` 已计算但未下发；`is_number` 作用于 `Vec`/自定义类型时直接编译报错。
