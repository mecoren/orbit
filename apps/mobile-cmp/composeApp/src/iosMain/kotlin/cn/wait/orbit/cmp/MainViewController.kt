package cn.wait.orbit.cmp

import androidx.compose.ui.window.ComposeUIViewController

/** iOS 薄壳入口：Swift 侧 `MainViewControllerKt.MainViewController()`。 */
fun MainViewController() = ComposeUIViewController { OrbitApp() }
