# 官方指令、组合函数与服务入口

同名同源的根/子路径入口合并显示；原始每入口记录和哈希见 `public-exports.tsv` / `catalog.json`。所有对应能力均待实现或待契约验收。

| 包 | 导出 | 分类/别名 | 来源 | Apex 局部 API | 状态 |
| --- | --- | --- | --- | --- | --- |
| element-plus | `ClickOutside` | directive | `package/es/directives/click-outside/index.mjs` | `apex_components::ClickOutsideDirective` · `crates/apex-components/src/directives.rs:12` | 待验收（仅有局部原生 API） |
| element-plus | `ElInfiniteScroll` | directive | `package/es/components/infinite-scroll/index.mjs` | `apex_components::widgets::primitives_v2::InfiniteScrollModel` · `crates/apex-components/src/widgets/primitives_v2.rs:314`<br>`apex_components::widgets::primitives_v2::infinite_scroll_view` · `crates/apex-components/src/widgets/primitives_v2.rs:340` | 待验收（仅有局部原生 API） |
| element-plus | `ElLoading` | service/plugin | `package/es/components/loading/index.mjs` | `apex_components::widgets::display::spinner` · `crates/apex-components/src/widgets/display.rs:147`<br>`apex_components::widgets::primitives_v2::LoadingBarModel` · `crates/apex-components/src/widgets/primitives_v2.rs:216` | 待验收（仅有局部原生 API） |
| element-plus | `ElLoadingDirective` | directive | `package/es/components/loading/src/directive.mjs` | `apex_components::widgets::display::spinner` · `crates/apex-components/src/widgets/display.rs:147`<br>`apex_components::widgets::primitives_v2::LoadingBarModel` · `crates/apex-components/src/widgets/primitives_v2.rs:216` | 待验收（仅有局部原生 API） |
| element-plus | `ElLoadingService` | service/plugin | `package/es/components/loading/src/service.mjs` | `apex_components::widgets::display::spinner` · `crates/apex-components/src/widgets/display.rs:147`<br>`apex_components::widgets::primitives_v2::LoadingBarModel` · `crates/apex-components/src/widgets/primitives_v2.rs:216` | 待验收（仅有局部原生 API） |
| element-plus | `ElMessage` | service/plugin | `package/es/components/message/src/method.mjs` | `apex_components::widgets::layout::ToastState` · `crates/apex-components/src/widgets/layout.rs:508`<br>`apex_components::widgets::layout::toast_host` · `crates/apex-components/src/widgets/layout.rs:576` | 待验收（仅有局部原生 API） |
| element-plus | `ElMessageBox` | service/plugin | `package/es/components/message-box/index.mjs` | `apex_components::OverlayRoot` · `crates/apex-components/src/overlay.rs:257`<br>`apex_components::widgets::layout::alert_dialog_view` · `crates/apex-components/src/widgets/layout.rs:228` | 待验收（仅有局部原生 API） |
| element-plus | `ElNotification` | service/plugin | `package/es/components/notification/src/notify.mjs` | `apex_components::widgets::primitives_v2::NotificationStack` · `crates/apex-components/src/widgets/primitives_v2.rs:249`<br>`apex_components::widgets::primitives_v2::notification_stack_view` · `crates/apex-components/src/widgets/primitives_v2.rs:267` | 待验收（仅有局部原生 API） |
| element-plus | `ElPopoverDirective` | directive | `package/es/components/popover/src/directive.mjs` | `apex_components::OverlayRoot` · `crates/apex-components/src/overlay.rs:257`<br>`apex_components::widgets::layout::popover_view` · `crates/apex-components/src/widgets/layout.rs:208` | 待验收（仅有局部原生 API） |
| element-plus | `FOCUSABLE_CHILDREN` | directive | `package/es/directives/trap-focus/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `Mousewheel` | directive | `package/es/directives/mousewheel/index.mjs` | `apex_components::MousewheelDirective` · `crates/apex-components/src/directives.rs:238`<br>`apex_components::NormalizedWheel` · `crates/apex-components/src/directives.rs:216` | 待验收（仅有局部原生 API） |
| element-plus | `REPEAT_DELAY` | directive | `package/es/directives/repeat-click/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `REPEAT_INTERVAL` | directive | `package/es/directives/repeat-click/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `SCOPE` | directive | `package/es/directives/mousewheel/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `TRAP_FOCUS_HANDLER` | directive | `package/es/directives/trap-focus/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `TrapFocus` | directive | `package/es/directives/trap-focus/index.mjs` | `apex_components::TrapFocusDirective` · `crates/apex-components/src/directives.rs:140` | 待验收（仅有局部原生 API） |
| element-plus | `createModelToggleComposable` | composable | `package/es/hooks/use-model-toggle/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `useAttrs` | composable | `package/es/hooks/use-attrs/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `useCalcInputWidth` | composable | `package/es/hooks/use-calc-input-width/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `useCascaderConfig` | composable | `package/es/components/cascader-panel/src/config.mjs` | `apex_components::widgets::catalog_v2::CascaderModel` · `crates/apex-components/src/widgets/catalog_v2.rs:172`<br>`apex_components::widgets::catalog_v2::cascader_view` · `crates/apex-components/src/widgets/catalog_v2.rs:200` | 待验收（仅有局部原生 API） |
| element-plus | `useComposition` | composable | `package/es/hooks/use-composition/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `useCursor` | composable | `package/es/hooks/use-cursor/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `useDelayedRender` | composable | `package/es/hooks/use-intermediate-render/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `useDelayedToggle` | composable | `package/es/hooks/use-delayed-toggle/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `useDeprecated` | composable | `package/es/hooks/use-deprecated/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `useDialog` | composable | `package/es/components/dialog/src/use-dialog.mjs` | `apex_components::OverlayRoot` · `crates/apex-components/src/overlay.rs:257` | 待验收（仅有局部原生 API） |
| element-plus | `useDisabled` | composable | `package/es/components/form/src/hooks/use-form-common-props.mjs` | `apex_components::FormModel` · `crates/apex-components/src/form.rs:354`<br>`apex_components::form_item` · `crates/apex-components/src/form.rs:406` | 待验收（仅有局部原生 API） |
| element-plus | `useDraggable` | composable | `package/es/hooks/use-draggable/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `useEmptyValues` | composable | `package/es/hooks/use-empty-values/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `useEscapeKeydown` | composable | `package/es/hooks/use-escape-keydown/index.mjs` | `apex_components::OverlayRoot` · `crates/apex-components/src/overlay.rs:257` | 待验收（仅有局部原生 API） |
| element-plus | `useFloating` | composable | `package/es/hooks/use-floating/index.mjs` | `apex_components::compute_overlay_rect` · `crates/apex-components/src/overlay.rs:413` | 待验收（仅有局部原生 API） |
| element-plus | `useFocus` | composable | `package/es/hooks/use-focus/index.mjs` | `apex_components::PressableState` · `crates/apex-components/src/primitives.rs:24`<br>`apex_components::FocusRingSpec` · `crates/apex-components/src/primitives.rs:200` | 待验收（仅有局部原生 API） |
| element-plus | `useFocusController` | composable | `package/es/hooks/use-focus-controller/index.mjs` | `apex_components::PressableState` · `crates/apex-components/src/primitives.rs:24`<br>`apex_components::RovingFocus` · `crates/apex-components/src/primitives.rs:122` | 待验收（仅有局部原生 API） |
| element-plus | `useFocusReason` | composable | `package/es/components/focus-trap/src/utils.mjs` | 未找到对应 API | 待实现 |
| element-plus | `useFormDisabled` | composable | `package/es/components/form/src/hooks/use-form-common-props.mjs` | `apex_components::FormModel` · `crates/apex-components/src/form.rs:354`<br>`apex_components::form_item` · `crates/apex-components/src/form.rs:406` | 待验收（仅有局部原生 API） |
| element-plus | `useFormItem` | composable | `package/es/components/form/src/hooks/use-form-item.mjs` | `apex_components::FormModel` · `crates/apex-components/src/form.rs:354`<br>`apex_components::form_item` · `crates/apex-components/src/form.rs:406` | 待验收（仅有局部原生 API） |
| element-plus | `useFormItemInputId` | composable | `package/es/components/form/src/hooks/use-form-item.mjs` | `apex_components::FormModel` · `crates/apex-components/src/form.rs:354`<br>`apex_components::form_item` · `crates/apex-components/src/form.rs:406` | 待验收（仅有局部原生 API） |
| element-plus | `useFormSize` | composable | `package/es/components/form/src/hooks/use-form-common-props.mjs` | `apex_components::FormModel` · `crates/apex-components/src/form.rs:354`<br>`apex_components::form_item` · `crates/apex-components/src/form.rs:406` | 待验收（仅有局部原生 API） |
| element-plus | `useForwardRef` | composable | `package/es/hooks/use-forward-ref/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `useForwardRefDirective` | composable | `package/es/hooks/use-forward-ref/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `useGetDerivedNamespace` | composable | `package/es/hooks/use-namespace/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `useGlobalComponentSettings` | composable | `package/es/components/config-provider/src/hooks/use-global-config.mjs` | `apex_components::ConfigProvider` · `crates/apex-components/src/config.rs:560`<br>`apex_components::UiConfig` · `crates/apex-components/src/config.rs:158` | 待验收（仅有局部原生 API） |
| element-plus | `useGlobalConfig` | composable | `package/es/components/config-provider/src/hooks/use-global-config.mjs` | `apex_components::ConfigProvider` · `crates/apex-components/src/config.rs:560`<br>`apex_components::UiConfig` · `crates/apex-components/src/config.rs:158` | 待验收（仅有局部原生 API） |
| element-plus | `useGlobalSize` | composable | `package/es/hooks/use-size/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `useId` | composable | `package/es/hooks/use-id/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `useIdInjection` | composable | `package/es/hooks/use-id/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `useLocale` | composable | `package/es/hooks/use-locale/index.mjs` | `apex_app::I18n` · `crates/apex-app/src/i18n.rs:168` | 待验收（仅有局部原生 API） |
| element-plus | `useLockscreen` | composable | `package/es/hooks/use-lockscreen/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `useModal` | composable | `package/es/hooks/use-modal/index.mjs` | `apex_components::OverlayRoot` · `crates/apex-components/src/overlay.rs:257` | 待验收（仅有局部原生 API） |
| element-plus | `useModelToggle` | composable | `package/es/hooks/use-model-toggle/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `useNamespace` | composable | `package/es/hooks/use-namespace/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `useOrderedChildren` | composable | `package/es/hooks/use-ordered-children/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `usePopper` | composable | `package/es/hooks/use-popper/index.mjs` | `apex_components::compute_overlay_rect` · `crates/apex-components/src/overlay.rs:413`<br>`apex_components::OverlayRoot` · `crates/apex-components/src/overlay.rs:257` | 待验收（仅有局部原生 API） |
| element-plus | `usePopperContainer` | composable | `package/es/hooks/use-popper-container/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `usePopperContainerId` | composable | `package/es/hooks/use-popper-container/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `usePreventGlobal` | composable | `package/es/hooks/use-prevent-global/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `useProp` | composable | `package/es/hooks/use-prop/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `useSameTarget` | composable | `package/es/hooks/use-same-target/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `useSize` | composable | `package/es/components/form/src/hooks/use-form-common-props.mjs` | `apex_components::FormModel` · `crates/apex-components/src/form.rs:354`<br>`apex_components::form_item` · `crates/apex-components/src/form.rs:406` | 待验收（仅有局部原生 API） |
| element-plus | `useSizeProp` | composable | `package/es/hooks/use-size/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `useSpace` | composable | `package/es/components/space/src/use-space.mjs` | `apex_components::widgets::primitives_v2::space_view` · `crates/apex-components/src/widgets/primitives_v2.rs:40`<br>`apex_components::widgets::layout::flow` · `crates/apex-components/src/widgets/layout.rs:11` | 待验收（仅有局部原生 API） |
| element-plus | `useTeleport` | composable | `package/es/hooks/use-teleport/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `useThrottleRender` | composable | `package/es/hooks/use-throttle-render/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `useTimeout` | composable | `package/es/hooks/use-timeout/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `useTooltipModelToggle` | composable | `package/es/components/tooltip/src/tooltip.mjs` | `apex_components::OverlayRoot` · `crates/apex-components/src/overlay.rs:257`<br>`apex_components::widgets::layout::tooltip_view` · `crates/apex-components/src/widgets/layout.rs:341` | 待验收（仅有局部原生 API） |
| element-plus | `useTransitionFallthrough` | composable | `package/es/hooks/use-transition-fallthrough/index.mjs` | 未找到对应 API | 待实现 |
| element-plus | `useZIndex` | composable | `package/es/hooks/use-z-index/index.mjs` | `apex_components::OverlayRoot` · `crates/apex-components/src/overlay.rs:257` | 待验收（仅有局部原生 API） |
| element-plus | `vLoading` | directive-alias → `ElLoadingDirective` | `package/es/components/loading/src/directive.mjs` | `apex_components::widgets::display::spinner` · `crates/apex-components/src/widgets/display.rs:147`<br>`apex_components::widgets::primitives_v2::LoadingBarModel` · `crates/apex-components/src/widgets/primitives_v2.rs:216` | 待验收（仅有局部原生 API） |
| element-plus | `vRepeatClick` | directive | `package/es/directives/repeat-click/index.mjs` | `apex_components::RepeatClickDirective` · `crates/apex-components/src/directives.rs:57` | 待验收（仅有局部原生 API） |
| naive-ui | `createDiscreteApi` | service/plugin | `package/es/discrete/src/discrete.mjs` | `apex_components::widgets::layout::ToastState` · `crates/apex-components/src/widgets/layout.rs:508`<br>`apex_components::OverlayRoot` · `crates/apex-components/src/overlay.rs:257` | 待验收（仅有局部原生 API） |
| naive-ui | `useDialog` | composable | `package/es/dialog/src/composables.mjs` | `apex_components::OverlayRoot` · `crates/apex-components/src/overlay.rs:257` | 待验收（仅有局部原生 API） |
| naive-ui | `useDialogReactiveList` | composable | `package/es/dialog/src/composables.mjs` | `apex_components::OverlayRoot` · `crates/apex-components/src/overlay.rs:257`<br>`apex_components::widgets::layout::dialog_view` · `crates/apex-components/src/widgets/layout.rs:213`<br>`apex_components::widgets::layout::alert_dialog_view` · `crates/apex-components/src/widgets/layout.rs:228` | 待验收（仅有局部原生 API） |
| naive-ui | `useLoadingBar` | composable | `package/es/loading-bar/src/use-loading-bar.mjs` | `apex_components::widgets::primitives_v2::LoadingBarModel` · `crates/apex-components/src/widgets/primitives_v2.rs:216` | 待验收（仅有局部原生 API） |
| naive-ui | `useMessage` | composable | `package/es/message/src/use-message.mjs` | `apex_components::widgets::layout::ToastState` · `crates/apex-components/src/widgets/layout.rs:508` | 待验收（仅有局部原生 API） |
| naive-ui | `useModal` | composable | `package/es/modal/src/composables.mjs` | `apex_components::OverlayRoot` · `crates/apex-components/src/overlay.rs:257` | 待验收（仅有局部原生 API） |
| naive-ui | `useModalReactiveList` | composable | `package/es/modal/src/composables.mjs` | `apex_components::OverlayRoot` · `crates/apex-components/src/overlay.rs:257`<br>`apex_components::widgets::layout::dialog_view` · `crates/apex-components/src/widgets/layout.rs:213` | 待验收（仅有局部原生 API） |
| naive-ui | `useNotification` | composable | `package/es/notification/src/use-notification.mjs` | `apex_components::widgets::primitives_v2::NotificationStack` · `crates/apex-components/src/widgets/primitives_v2.rs:249` | 待验收（仅有局部原生 API） |
| naive-ui | `useOsTheme` | composable | `package/es/index.mjs` | `apex_components::SystemPreferences` · `crates/apex-components/src/theme.rs:440` | 待验收（仅有局部原生 API） |
| naive-ui | `useThemeVars` | composable | `package/es/composables/use-theme-vars.mjs` | `apex_components::DesignTokens` · `crates/apex-components/src/config.rs:45`<br>`apex_components::Theme` · `crates/apex-components/src/theme.rs:485` | 待验收（仅有局部原生 API） |
