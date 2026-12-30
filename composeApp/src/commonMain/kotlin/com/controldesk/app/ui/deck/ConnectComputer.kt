package com.controldesk.app.ui.deck

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.controldesk.app.theme.DeskColors

@Composable
fun ConnectComputer(onConnect: () -> Unit) {
    Column(
        Modifier.fillMaxSize().background(DeskColors.ScreenGradient).padding(horizontal = 28.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text("Control Desk", color = DeskColors.TextPrimary, fontSize = 26.sp)
        Text(
            "Conecte seu Mac, Windows ou Ubuntu para usar este aparelho como um deck de teclas.",
            color = DeskColors.TextMuted,
            fontSize = 15.sp,
            textAlign = TextAlign.Center,
        )
        Button(
            onClick = onConnect,
            colors = ButtonDefaults.buttonColors(containerColor = DeskColors.Accent),
            shape = RoundedCornerShape(14.dp),
        ) {
            Text("Conectar computador")
        }
    }
}
