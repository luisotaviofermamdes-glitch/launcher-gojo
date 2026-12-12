package com.gojo.launcher

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

private val Page = Color(0xFF0A0919)
private val Panel = Color(0xFF17152A)
private val Violet = Color(0xFF8067FF)
private val Muted = Color(0xFFAAA6C2)

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent { GojoApp() }
    }
}

@Composable
private fun GojoApp() {
    val context = LocalContext.current
    var tab by remember { mutableStateOf("Início") }
    var message by remember { mutableStateOf("Bem-vindo ao Gojo para Android.") }

    MaterialTheme(
        colorScheme = darkColorScheme(
            primary = Violet,
            background = Page,
            surface = Panel,
            onBackground = Color.White,
            onSurface = Color.White
        )
    ) {
        Scaffold(containerColor = Page, bottomBar = {
            NavigationBar(containerColor = Panel) {
                listOf("Início", "Versões", "Mods").forEach { item ->
                    NavigationBarItem(
                        selected = tab == item,
                        onClick = { tab = item },
                        icon = { Text(when (item) { "Início" -> "⌂"; "Versões" -> "▤"; else -> "◇" }, fontSize = 20.sp) },
                        label = { Text(item) },
                        colors = NavigationBarItemDefaults.colors(
                            selectedIconColor = Color.White,
                            selectedTextColor = Color.White,
                            indicatorColor = Violet.copy(alpha = 0.35f),
                            unselectedTextColor = Muted
                        )
                    )
                }
            }
        }) { padding ->
            LazyColumn(
                modifier = Modifier.fillMaxSize().background(Page).padding(padding),
                contentPadding = PaddingValues(20.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp)
            ) {
                item {
                    Text("GOJO", color = Color.White, fontSize = 30.sp, fontWeight = FontWeight.Black)
                    Text("MINECRAFT LAUNCHER • ANDROID", color = Muted, fontSize = 11.sp, letterSpacing = 2.sp)
                }
                when (tab) {
                    "Início" -> {
                        item {
                            Card(colors = CardDefaults.cardColors(containerColor = Panel), shape = RoundedCornerShape(22.dp)) {
                                Column(Modifier.padding(20.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                                    Text("O teu Minecraft, num só lugar", fontSize = 22.sp, fontWeight = FontWeight.Bold)
                                    Text("O Gojo Android está em desenvolvimento. Podes abrir uma instalação compatível que já tenhas no telemóvel.", color = Muted)
                                    Button(
                                        onClick = {
                                            val intent = context.packageManager.getLaunchIntentForPackage("net.kdt.pojavlaunch")
                                            if (intent != null) context.startActivity(intent)
                                            else message = "Não encontrei o PojavLauncher. Instala-o pela fonte oficial para jogar Minecraft Java no Android."
                                        },
                                        modifier = Modifier.fillMaxWidth(),
                                        colors = ButtonDefaults.buttonColors(containerColor = Violet)
                                    ) { Text("▶  ABRIR MINECRAFT JAVA") }
                                    OutlinedButton(
                                        onClick = {
                                            val intent = context.packageManager.getLaunchIntentForPackage("com.mojang.minecraftpe")
                                            if (intent != null) context.startActivity(intent)
                                            else message = "Minecraft Bedrock não está instalado neste telemóvel."
                                        },
                                        modifier = Modifier.fillMaxWidth()
                                    ) { Text("ABRIR MINECRAFT BEDROCK") }
                                }
                            }
                        }
                        item { InfoCard("Estado", message) }
                        item { InfoCard("Compatibilidade", "Java no Android usa um motor próprio, como o PojavLauncher. O Gojo ainda não inclui esse motor.") }
                    }
                    "Versões" -> {
                        item { InfoCard("Versões Minecraft", "A gestão e instalação de versões Android ainda está a ser preparada. As versões do PC não podem ser instaladas diretamente no Android.") }
                        item { InfoCard("Próximo passo", "Integrar a gestão de versões com o motor Java Android e testar os perfis antes de ativar o botão de instalação.") }
                    }
                    else -> {
                        item {
                            Card(colors = CardDefaults.cardColors(containerColor = Panel), shape = RoundedCornerShape(22.dp)) {
                                Column(Modifier.padding(20.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                                    Text("Catálogo de mods", fontSize = 21.sp, fontWeight = FontWeight.Bold)
                                    Text("Abre o catálogo Modrinth para encontrar mods. Confirma sempre a versão do Minecraft e o loader antes de instalar.", color = Muted)
                                    Button(
                                        onClick = {
                                            val intent = Intent(Intent.ACTION_VIEW, Uri.parse("https://modrinth.com/mods"))
                                            context.startActivity(intent)
                                        },
                                        modifier = Modifier.fillMaxWidth(),
                                        colors = ButtonDefaults.buttonColors(containerColor = Violet)
                                    ) { Text("EXPLORAR MODRINTH") }
                                }
                            }
                        }
                        item { InfoCard("Loaders", "Fabric, Forge, NeoForge e Quilt serão integrados depois de existir um motor de instalação compatível com Android.") }
                    }
                }
                item {
                    Text("GOJO ANDROID • PRÉ-VISUALIZAÇÃO 0.1.0", color = Muted, fontSize = 10.sp, modifier = Modifier.padding(top = 12.dp))
                }
            }
        }
    }
}

@Composable
private fun InfoCard(title: String, body: String) {
    Card(colors = CardDefaults.cardColors(containerColor = Panel), shape = RoundedCornerShape(18.dp)) {
        Column(Modifier.fillMaxWidth().padding(18.dp), verticalArrangement = Arrangement.spacedBy(7.dp)) {
            Text(title, color = Violet, fontWeight = FontWeight.Bold)
            Text(body, color = Muted, fontSize = 14.sp)
        }
    }
}
