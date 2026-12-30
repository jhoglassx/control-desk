package com.controldesk.app

import androidx.compose.ui.window.ComposeUIViewController
import com.controldesk.app.di.appModule
import com.controldesk.app.di.platformModule
import com.controldesk.logging.ControlDeskLog
import org.koin.core.context.startKoin
import platform.UIKit.UIApplication
import platform.UIKit.UIViewController

fun MainViewController(): UIViewController {
    ControlDeskLog.init()
    startKoin {
        modules(appModule(), platformModule())
    }
    // A deck stays lit, as on Android. A locked phone would not ring its timers either.
    UIApplication.sharedApplication.idleTimerDisabled = true
    return ComposeUIViewController { App() }
}
