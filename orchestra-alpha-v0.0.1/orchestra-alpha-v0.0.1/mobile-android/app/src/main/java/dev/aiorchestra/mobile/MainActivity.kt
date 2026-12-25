package dev.aiorchestra.mobile

import android.content.Context
import android.content.Intent
import android.os.BatteryManager
import android.os.Build
import android.os.Bundle
import android.os.PowerManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.Send
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.aiorchestra.mobile.data.*
import dev.aiorchestra.mobile.ui.theme.OrchestraTheme
import kotlinx.coroutines.launch
import java.util.UUID
import java.util.concurrent.atomic.AtomicBoolean

private enum class Tab(val label: String, val icon: ImageVector) {
    Home("Home", Icons.Outlined.Home),
    Chat("Chat", Icons.Outlined.ChatBubbleOutline),
    Missions("Missions", Icons.Outlined.Flag),
    Knowledge("Knowledge", Icons.Outlined.Hub),
    More("More", Icons.Outlined.Tune)
}

class MainActivity : ComponentActivity() {
    private var sharedTextState = mutableStateOf("")
    private var lastTrimLevel = mutableStateOf(0)

    override fun onTrimMemory(level: Int) {
        super.onTrimMemory(level)
        lastTrimLevel.value = level
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        OrchestraNotifications.ensureChannels(this)
        sharedTextState.value = extractSharedText(intent)
        setContent {
            val context = LocalContext.current
            val store = remember { KeystoreStore(context) }
            var darkMode by remember { mutableStateOf(store.loadDarkMode()) }
            var dynamicColor by remember { mutableStateOf(store.loadDynamicColor()) }

            OrchestraTheme(darkTheme = darkMode, dynamicColor = dynamicColor) {
                OrchestraApp(
                    store = store,
                    darkMode = darkMode,
                    dynamicColor = dynamicColor,
                    initialSharedText = sharedTextState.value,
                    onToggleDark = {
                        darkMode = it
                        store.saveDarkMode(it)
                    },
                    onToggleDynamic = {
                        dynamicColor = it
                        store.saveDynamicColor(it)
                    }
                )
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        val shared = extractSharedText(intent)
        if (shared.isNotEmpty()) {
            sharedTextState.value = shared
        }
    }

    private fun extractSharedText(intent: Intent?): String {
        if (intent?.action != Intent.ACTION_SEND || intent.type != "text/plain") return ""
        return intent.getStringExtra(Intent.EXTRA_TEXT)?.trim()?.take(4096) ?: ""
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun OrchestraApp(
    store: KeystoreStore,
    darkMode: Boolean,
    dynamicColor: Boolean,
    initialSharedText: String,
    onToggleDark: (Boolean) -> Unit,
    onToggleDynamic: (Boolean) -> Unit
) {
    val scope = rememberCoroutineScope()
    val haptics = LocalHapticFeedback.current

    var activeTab by remember { mutableStateOf(if (initialSharedText.isNotEmpty()) Tab.Chat else Tab.Home) }
    var pairingToken by remember { mutableStateOf(store.loadPairingToken()) }
    var health by remember { mutableStateOf(LaptopHealth(online = false, note = "Checking bridge...")) }
    var guardian by remember { mutableStateOf<GuardianSnapshot?>(null) }
    var missions by remember { mutableStateOf<List<MissionItem>>(emptyList()) }
    var nanoProfiles by remember { mutableStateOf(OrchestraClient.defaultNanoProfiles()) }
    var nanoConfig by remember { mutableStateOf(store.loadNanoConfig()) }
    val ctx = LocalContext.current
    val hwSnapshot = remember(activeTab, health.online) { HardwareProbe.probe(ctx) }
    var geminiProbe by remember { mutableStateOf<GeminiNanoProbeResult?>(null) }
    var messages by remember { mutableStateOf(store.loadMessages()) }
    var routingMode by remember { mutableStateOf("Auto") }
    var chatBusy by remember { mutableStateOf(false) }
    var cancelFlag by remember { mutableStateOf(AtomicBoolean(false)) }

    LaunchedEffect(Unit) {
        geminiProbe = GeminiNanoProvider.probe()
    }

    fun refreshBridge() {
        scope.launch {
            health = OrchestraClient.checkHealth(pairingToken)
            if (health.online) {
                guardian = OrchestraClient.fetchGuardian(pairingToken)
                missions = OrchestraClient.fetchMissions(pairingToken)
                nanoProfiles = OrchestraClient.fetchNanoProfiles(pairingToken)
            }
        }
    }

    LaunchedEffect(pairingToken) { refreshBridge() }

    Scaffold(
        modifier = Modifier.fillMaxSize(),
        containerColor = MaterialTheme.colorScheme.background,
        topBar = {
            TopAppBar(
                colors = TopAppBarDefaults.topAppBarColors(
                    containerColor = MaterialTheme.colorScheme.surface,
                    titleContentColor = MaterialTheme.colorScheme.onSurface
                ),
                title = {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        Box(
                            modifier = Modifier
                                .size(28.dp)
                                .clip(RoundedCornerShape(8.dp))
                                .background(MaterialTheme.colorScheme.primaryContainer),
                            contentAlignment = Alignment.Center
                        ) {
                            Icon(
                                Icons.Outlined.AutoAwesome,
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.primary,
                                modifier = Modifier.size(16.dp)
                            )
                        }
                        Column {
                            Text("AI Orchestra", fontWeight = FontWeight.SemiBold, fontSize = 16.sp)
                            Text(
                                if (health.online) "Bridge Online · v${health.version}" else "Standalone · On-Device Reflex",
                                fontSize = 11.sp,
                                color = if (health.online) MaterialTheme.colorScheme.secondary else MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }
                    }
                },
                actions = {
                    IconButton(onClick = {
                        haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        refreshBridge()
                    }) {
                        Icon(Icons.Outlined.Refresh, contentDescription = "Refresh Bridge")
                    }
                }
            )
        },
        bottomBar = {
            NavigationBar(containerColor = MaterialTheme.colorScheme.surface) {
                Tab.entries.forEach { tab ->
                    NavigationBarItem(
                        selected = activeTab == tab,
                        onClick = {
                            haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            activeTab = tab
                        },
                        icon = { Icon(tab.icon, contentDescription = tab.label) },
                        label = { Text(tab.label, maxLines = 1, overflow = TextOverflow.Ellipsis) }
                    )
                }
            }
        }
    ) { padding ->
        Box(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
                .imePadding()
        ) {
            when (activeTab) {
                Tab.Home -> HomeScreen(
                    health = health,
                    guardian = guardian,
                    missionCount = missions.size,
                    messageCount = messages.size,
                    onOpenChat = { activeTab = Tab.Chat },
                    onOpenMissions = { activeTab = Tab.Missions },
                    onOpenGuardian = { activeTab = Tab.More },
                    onRefresh = { refreshBridge() }
                )

                Tab.Chat -> ChatScreen(
                    messages = messages,
                    initialDraft = initialSharedText,
                    routingMode = routingMode,
                    busy = chatBusy,
                    laptopOnline = health.online,
                    onChangeMode = { routingMode = it },
                    onStop = {
                        cancelFlag.set(true)
                        haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                        scope.launch { OrchestraClient.cancelServerActive(pairingToken) }
                    },
                    onClear = {
                        messages = emptyList()
                        store.clearHistory()
                    },
                    onSend = { prompt ->
                        val clean = prompt.trim()
                        if (clean.isEmpty() || chatBusy) return@ChatScreen
                        haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        val userMsg = ChatEntry(UUID.randomUUID().toString(), "user", clean)
                        messages = messages + userMsg
                        store.saveMessages(messages)
                        chatBusy = true
                        val currentCancel = AtomicBoolean(false)
                        cancelFlag = currentCancel
                        scope.launch {
                            val local = if (routingMode != "Laptop") ReflexEngine.trySolve(clean) else null
                            if (local != null) {
                                messages = messages + ChatEntry(
                                    id = UUID.randomUUID().toString(),
                                    role = "assistant",
                                    content = local.answer,
                                    backend = "on_device_reflex",
                                    verification = local.method,
                                    tokensUsed = 0,
                                    durationMs = local.durationMs
                                )
                            } else if (routingMode == "Reflex") {
                                messages = messages + ChatEntry(
                                    id = UUID.randomUUID().toString(),
                                    role = "assistant",
                                    content = "Phone-Only Privacy mode: deterministic Reflex handles arithmetic, percentages, and unit conversions offline.",
                                    backend = "on_device_reflex",
                                    verification = "not performed"
                                )
                            } else if (routingMode == "Nano") {
                                val streamId = UUID.randomUUID().toString()
                                messages = messages + ChatEntry(
                                    id = streamId,
                                    role = "assistant",
                                    content = "…",
                                    backend = "gemini_nano_aicore",
                                    verification = "streaming (on-device AICore)"
                                )
                                val res = GeminiNanoProvider.generateStream(
                                    prompt = clean,
                                    onPartial = { partial ->
                                        messages = messages.map { m ->
                                            if (m.id == streamId) m.copy(content = partial) else m
                                        }
                                    }
                                )
                                messages = messages.map { m ->
                                    if (m.id == streamId) m.copy(
                                        content = if (res.ok) res.text else (res.error ?: "Gemini Nano unavailable"),
                                        backend = "gemini_nano_aicore",
                                        verification = if (res.ok)
                                            "completed · ttft=${res.ttftMs}ms · ${res.chunkCount} chunks (AICore system-managed)"
                                        else "unavailable",
                                        tokensUsed = res.chunkCount.toLong(),
                                        durationMs = res.durationMs
                                    ) else m
                                }
                            } else {
                                val streamId = UUID.randomUUID().toString()
                                messages = messages + ChatEntry(
                                    id = streamId,
                                    role = "assistant",
                                    content = "…",
                                    backend = "laptop_ollama_stream:qwen2.5:0.5b",
                                    verification = "streaming"
                                )
                                val res = OrchestraClient.streamLaptopChat(
                                    token = pairingToken,
                                    prompt = clean,
                                    model = "qwen2.5:0.5b",
                                    cancelled = currentCancel,
                                    onToken = { partial ->
                                        messages = messages.map { m ->
                                            if (m.id == streamId) m.copy(content = partial) else m
                                        }
                                    }
                                )
                                messages = messages.map { m ->
                                    if (m.id == streamId) m.copy(
                                        content = res.answer,
                                        backend = res.backend,
                                        verification = "${res.status} · ${res.verification}",
                                        tokensUsed = res.tokensUsed,
                                        durationMs = res.durationMs
                                    ) else m
                                }
                            }
                            store.saveMessages(messages)
                            chatBusy = false
                        }
                    }
                )

                Tab.Missions -> MissionsScreen(
                    missions = missions,
                    online = health.online,
                    onCreate = { objective ->
                        val id = "mob-${System.currentTimeMillis() % 100000}"
                        scope.launch {
                            if (OrchestraClient.createMission(pairingToken, id, objective)) {
                                haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                                missions = OrchestraClient.fetchMissions(pairingToken)
                            }
                        }
                    },
                    onRefresh = { refreshBridge() }
                )

                Tab.Knowledge -> KnowledgeScreen(
                    hw = hwSnapshot,
                    geminiProbe = geminiProbe,
                    nanoConfig = nanoConfig,
                    nanoProfiles = nanoProfiles,
                    laptopOnline = health.online,
                    onRefreshGemini = {
                        scope.launch { geminiProbe = GeminiNanoProvider.probe() }
                    },
                    onUpdateConfig = { updated ->
                        nanoConfig = updated
                        store.saveNanoConfig(updated)
                    }
                )

                Tab.More -> MoreScreen(
                    guardian = guardian,
                    health = health,
                    pairingToken = pairingToken,
                    darkMode = darkMode,
                    dynamicColor = dynamicColor,
                    onSaveToken = { tok ->
                        pairingToken = tok
                        store.savePairingToken(tok)
                        refreshBridge()
                    },
                    onToggleDark = onToggleDark,
                    onToggleDynamic = onToggleDynamic
                )
            }
        }
    }
}

@Composable
private fun HomeScreen(
    health: LaptopHealth,
    guardian: GuardianSnapshot?,
    missionCount: Int,
    messageCount: Int,
    onOpenChat: () -> Unit,
    onOpenMissions: () -> Unit,
    onOpenGuardian: () -> Unit,
    onRefresh: () -> Unit
) {
    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        item {
            Card(
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline.copy(alpha = 0.5f)),
                shape = RoundedCornerShape(18.dp)
            ) {
                Column(Modifier.padding(18.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Box(
                            Modifier
                                .size(9.dp)
                                .clip(CircleShape)
                                .background(if (health.online) Color(0xFF34D399) else Color(0xFFFBBF24))
                        )
                        Text(
                            if (health.online) "Laptop Bridge Connected" else "Offline Mode (Reflex Active)",
                            fontWeight = FontWeight.SemiBold,
                            fontSize = 16.sp
                        )
                    }
                    Text(
                        health.note,
                        fontSize = 13.sp,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Button(onClick = onOpenChat, shape = RoundedCornerShape(12.dp)) {
                            Text("Open Chat")
                        }
                        OutlinedButton(onClick = onRefresh, shape = RoundedCornerShape(12.dp)) {
                            Text("Sync")
                        }
                    }
                }
            }
        }

        item {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                MetricTile("Missions", missionCount.toString(), "SQLite Durable", Modifier.weight(1f), onOpenMissions)
                MetricTile("History", messageCount.toString(), "Cached Local", Modifier.weight(1f), onOpenChat)
            }
        }

        item {
            Card(
                onClick = onOpenGuardian,
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline.copy(alpha = 0.5f)),
                shape = RoundedCornerShape(16.dp)
            ) {
                Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Text("Guardian Host Health (Read-Only)", fontWeight = FontWeight.SemiBold, fontSize = 14.sp)
                    if (guardian != null) {
                        val availG = String.format(java.util.Locale.US, "%.1f", guardian.memAvailableMib / 1024.0)
                        val totG = String.format(java.util.Locale.US, "%.1f", guardian.memTotalMib / 1024.0)
                        Text(
                            "RAM $availG / $totG GiB · tmpfs ${guardian.tmpFreeGib} GiB free · CPU ${guardian.cpuTempMaxC}°C",
                            fontSize = 12.5.sp,
                            fontFamily = FontFamily.Monospace,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                        Text(
                            "Btrfs corruption_errs: ${guardian.btrfsCorruptionErrs} (preserved read-only)",
                            fontSize = 12.sp,
                            color = if (guardian.btrfsCorruptionErrs > 0) Color(0xFFFBBF24) else MaterialTheme.colorScheme.secondary
                        )
                    } else {
                        Text(
                            "Pair via ADB reverse loopback (127.0.0.1:8787) to stream live laptop Guardian telemetry.",
                            fontSize = 12.5.sp,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                }
            }
        }

        item {
            val ctx = LocalContext.current
            val bm = remember { ctx.getSystemService(Context.BATTERY_SERVICE) as? BatteryManager }
            val pm = remember { ctx.getSystemService(Context.POWER_SERVICE) as? PowerManager }
            val battPct = bm?.getIntProperty(BatteryManager.BATTERY_PROPERTY_CAPACITY) ?: -1
            val thermalLabel = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                when (pm?.currentThermalStatus) {
                    PowerManager.THERMAL_STATUS_NONE -> "Nominal"
                    PowerManager.THERMAL_STATUS_LIGHT -> "Light"
                    PowerManager.THERMAL_STATUS_MODERATE -> "Moderate"
                    PowerManager.THERMAL_STATUS_SEVERE -> "Severe (throttle)"
                    else -> "Normal"
                }
            } else "n/a"
            Card(
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline.copy(alpha = 0.5f)),
                shape = RoundedCornerShape(16.dp)
            ) {
                Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text("Device & Mobile Governor", fontWeight = FontWeight.SemiBold, fontSize = 14.sp)
                    Text(
                        "Pixel 10 (${android.os.Build.DEVICE}) · Android ${android.os.Build.VERSION.RELEASE} · Battery ${if (battPct >= 0) "$battPct%" else "n/a"} · Thermal $thermalLabel",
                        fontSize = 12.5.sp,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    Text(
                        "Orchestra Genesis v2.0.0-genesis.3 · R8 + Material You",
                        fontSize = 11.5.sp,
                        fontFamily = FontFamily.Monospace,
                        color = MaterialTheme.colorScheme.primary
                    )
                }
            }
        }
    }
}

@Composable
private fun MetricTile(title: String, value: String, subtitle: String, modifier: Modifier, onClick: () -> Unit) {
    Card(
        onClick = onClick,
        modifier = modifier,
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline.copy(alpha = 0.5f)),
        shape = RoundedCornerShape(16.dp)
    ) {
        Column(Modifier.padding(14.dp)) {
            Text(title, fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Text(value, fontSize = 24.sp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace)
            Text(subtitle, fontSize = 11.sp, color = MaterialTheme.colorScheme.primary)
        }
    }
}

@Composable
private fun ChatScreen(
    messages: List<ChatEntry>,
    initialDraft: String,
    routingMode: String,
    busy: Boolean,
    laptopOnline: Boolean,
    onChangeMode: (String) -> Unit,
    onStop: () -> Unit,
    onClear: () -> Unit,
    onSend: (String) -> Unit
) {
    var draft by remember(initialDraft) { mutableStateOf(initialDraft) }
    val listState = rememberLazyListState()

    LaunchedEffect(messages.size) {
        if (messages.isNotEmpty()) listState.animateScrollToItem(messages.size - 1)
    }

    Column(Modifier.fillMaxSize()) {
        LazyRow(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 12.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            items(listOf("Auto", "Nano", "Reflex", "Laptop")) { m ->
                FilterChip(
                    selected = routingMode == m,
                    onClick = { onChangeMode(m) },
                    label = { Text(if (m == "Laptop") (if (laptopOnline) "Laptop ●" else "Laptop ○") else m) }
                )
            }
            item {
                TextButton(onClick = onClear) { Text("Clear") }
            }
        }

        if (messages.isEmpty()) {
            Box(Modifier.weight(1f).fillMaxWidth().padding(24.dp), contentAlignment = Alignment.Center) {
                Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Text("Orchestra Mobile Chat", fontWeight = FontWeight.SemiBold, fontSize = 18.sp)
                    Text(
                        "Try offline deterministic Reflex or route to your laptop's qwen2.5:0.5b over ADB reverse.",
                        fontSize = 13.sp,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        items(listOf("Compute 42 * 13", "15% of 240", "10 km to mi")) { sample ->
                            AssistChip(onClick = { onSend(sample) }, label = { Text(sample) })
                        }
                    }
                }
            }
        } else {
            LazyColumn(
                state = listState,
                modifier = Modifier.weight(1f).fillMaxWidth(),
                contentPadding = PaddingValues(14.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                items(messages, key = { it.id }) { msg ->
                    val isUser = msg.role == "user"
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = if (isUser) Arrangement.End else Arrangement.Start
                    ) {
                        Surface(
                            color = if (isUser) MaterialTheme.colorScheme.primaryContainer else MaterialTheme.colorScheme.surface,
                            shape = RoundedCornerShape(16.dp),
                            border = if (isUser) null else BorderStroke(1.dp, MaterialTheme.colorScheme.outline.copy(alpha = 0.5f)),
                            modifier = Modifier.widthIn(max = 310.dp)
                        ) {
                            Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                Text(msg.content, fontSize = 14.5.sp)
                                if (!isUser && msg.backend.isNotEmpty()) {
                                    Text(
                                        "${msg.backend} · ${msg.durationMs}ms · ${msg.tokensUsed} tok",
                                        fontSize = 10.5.sp,
                                        fontFamily = FontFamily.Monospace,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant
                                    )
                                    Text(
                                        msg.verification,
                                        fontSize = 10.5.sp,
                                        color = if (msg.verification.startsWith("verified")) MaterialTheme.colorScheme.secondary else MaterialTheme.colorScheme.onSurfaceVariant
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }

        Surface(
            color = MaterialTheme.colorScheme.surface,
            tonalElevation = 2.dp
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 12.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                OutlinedTextField(
                    value = draft,
                    onValueChange = { draft = it },
                    modifier = Modifier.weight(1f),
                    placeholder = { Text("Ask or Compute 42 * 13...") },
                    singleLine = true,
                    shape = RoundedCornerShape(14.dp)
                )
                FilledIconButton(
                    enabled = busy || draft.isNotBlank(),
                    onClick = {
                        if (busy) {
                            onStop()
                        } else {
                            val toSend = draft
                            draft = ""
                            onSend(toSend)
                        }
                    }
                ) {
                    if (busy) {
                        Icon(Icons.Outlined.Stop, contentDescription = "Stop")
                    } else {
                        Icon(Icons.AutoMirrored.Outlined.Send, contentDescription = "Send")
                    }
                }
            }
        }
    }
}

@Composable
private fun MissionsScreen(
    missions: List<MissionItem>,
    online: Boolean,
    onCreate: (String) -> Unit,
    onRefresh: () -> Unit
) {
    var newGoal by remember { mutableStateOf("") }
    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        item {
            Card(
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline.copy(alpha = 0.5f)),
                shape = RoundedCornerShape(16.dp)
            ) {
                Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("Create Durable Mission (/goal)", fontWeight = FontWeight.SemiBold, fontSize = 14.sp)
                    OutlinedTextField(
                        value = newGoal,
                        onValueChange = { newGoal = it },
                        modifier = Modifier.fillMaxWidth(),
                        placeholder = { Text("Objective...") },
                        singleLine = true,
                        shape = RoundedCornerShape(12.dp)
                    )
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Button(
                            enabled = online && newGoal.isNotBlank(),
                            onClick = {
                                onCreate(newGoal.trim())
                                newGoal = ""
                            },
                            shape = RoundedCornerShape(10.dp)
                        ) { Text("Create") }
                        OutlinedButton(onClick = onRefresh, shape = RoundedCornerShape(10.dp)) { Text("Refresh") }
                    }
                }
            }
        }
        if (missions.isEmpty()) {
            item {
                Text(
                    if (online) "No durable SQLite missions recorded yet. Create one above."
                    else "Connect laptop bridge via ADB reverse to view and create persistent missions.",
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    fontSize = 13.sp
                )
            }
        } else {
            items(missions, key = { it.id }) { m ->
                Card(
                    colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                    border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline.copy(alpha = 0.5f)),
                    shape = RoundedCornerShape(16.dp)
                ) {
                    Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                            Text(m.id, fontFamily = FontFamily.Monospace, fontSize = 12.sp, color = MaterialTheme.colorScheme.primary)
                            Text(m.state.uppercase(), fontFamily = FontFamily.Monospace, fontSize = 11.sp, color = MaterialTheme.colorScheme.secondary)
                        }
                        Text(m.objective, fontWeight = FontWeight.Medium, fontSize = 14.sp)
                        if (m.checkpointNote.isNotEmpty()) {
                            Text("Checkpoint: ${m.checkpointNote}", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun KnowledgeScreen(
    hw: MobileHardwareSnapshot,
    geminiProbe: GeminiNanoProbeResult?,
    nanoConfig: NanoLabConfig,
    nanoProfiles: List<NanoCandidate>,
    laptopOnline: Boolean,
    onRefreshGemini: () -> Unit,
    onUpdateConfig: (NanoLabConfig) -> Unit
) {
    val adapters = remember(hw, laptopOnline) {
        NanoFusionEngine.buildAdapterMatrix(hw, laptopOnline)
    }
    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        item {
            Card(
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline.copy(alpha = 0.5f)),
                shape = RoundedCornerShape(16.dp)
            ) {
                Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(5.dp)) {
                    Text("Nano Fusion — Live Hardware Probe", fontWeight = FontWeight.SemiBold, fontSize = 15.sp)
                    Text(
                        "${hw.deviceName} · ${hw.soc}",
                        fontSize = 12.5.sp,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    Text(
                        "CPU ${hw.cpuCores} cores · ISA: ${hw.isaHighlights.joinToString(" ").ifEmpty { "arm64" }}",
                        fontSize = 11.5.sp,
                        fontFamily = FontFamily.Monospace,
                        color = MaterialTheme.colorScheme.primary
                    )
                    Text(
                        "Vulkan ${hw.vulkanVersion} (compute=${hw.vulkanCompute}) · ${hw.displayRefreshHz} Hz · AICore=${if (hw.aiCoreInstalled) "yes" else "no"}",
                        fontSize = 11.5.sp,
                        fontFamily = FontFamily.Monospace,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    Text(
                        "RAM ${hw.memAvailableMib}/${hw.memTotalMib} MiB (${hw.memoryPressure}) · Free ${hw.storageFreeGib} GiB",
                        fontSize = 11.5.sp,
                        fontFamily = FontFamily.Monospace,
                        color = if (hw.memoryPressure == "Normal") MaterialTheme.colorScheme.onSurfaceVariant else Color(0xFFFBBF24)
                    )
                    Text(
                        "Batt ${hw.batteryPct}%${if (hw.isCharging) "+" else ""} · ${hw.thermalStatus} · Headroom ${hw.thermalHeadroom?.let { String.format(java.util.Locale.US, "%.2f", it) } ?: "n/a"} · 0.5B fit=${hw.canFitModelMb(397)}",
                        fontSize = 11.sp,
                        fontFamily = FontFamily.Monospace,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
            }
        }

        item {
            Card(
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.primary.copy(alpha = 0.55f)),
                shape = RoundedCornerShape(16.dp)
            ) {
                Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(5.dp)) {
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                        Text("Gemini Nano (ML Kit GenAI 1.0.0)", fontWeight = FontWeight.SemiBold, fontSize = 14.5.sp)
                        Text(
                            geminiProbe?.statusLabel ?: "PROBING…",
                            fontSize = 11.sp,
                            fontFamily = FontFamily.Monospace,
                            color = if (geminiProbe?.statusLabel == "AVAILABLE") Color(0xFF34D399) else Color(0xFFFBBF24)
                        )
                    }
                    if (geminiProbe != null) {
                        if (geminiProbe.error != null) {
                            Text(geminiProbe.error, fontSize = 11.5.sp, fontFamily = FontFamily.Monospace, color = Color(0xFFF87171))
                        } else {
                            Text(
                                "model=${geminiProbe.baseModelName} · tokLimit=${geminiProbe.tokenLimit} · cache=${geminiProbe.cachingAvailable} · sysPrompt=${geminiProbe.systemPromptAvailable}",
                                fontSize = 11.5.sp,
                                fontFamily = FontFamily.Monospace,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                            Text(
                                "structOut=${geminiProbe.structuredOutputAvailable} · thinking=${geminiProbe.thinkingModeAvailable} · AICore system-managed",
                                fontSize = 11.sp,
                                fontFamily = FontFamily.Monospace,
                                color = MaterialTheme.colorScheme.primary
                            )
                        }
                    }
                    OutlinedButton(onClick = onRefreshGemini, shape = RoundedCornerShape(10.dp)) {
                        Text("Re-probe AICore")
                    }
                }
            }
        }

        item {
            Text("Inference Backend Capability Matrix (7 Adapters)", fontWeight = FontWeight.SemiBold, fontSize = 15.sp)
        }
        items(adapters, key = { it.id }) { a ->
            val badgeColor = when (a.status) {
                AdapterStatus.LIVE -> Color(0xFF34D399)
                AdapterStatus.AICORE_PRESENT -> MaterialTheme.colorScheme.primary
                AdapterStatus.PENDING_APPROVAL -> Color(0xFFFBBF24)
                AdapterStatus.UNSUPPORTED -> MaterialTheme.colorScheme.onSurfaceVariant
            }
            Card(
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline.copy(alpha = 0.5f)),
                shape = RoundedCornerShape(14.dp)
            ) {
                Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                        Text(a.name, fontWeight = FontWeight.SemiBold, fontSize = 13.5.sp)
                        Text(a.status.label, fontSize = 10.sp, fontFamily = FontFamily.Monospace, color = badgeColor)
                    }
                    Text("${a.hardwareClass} · direct=${a.supportsDirectControl}", fontSize = 11.sp, fontFamily = FontFamily.Monospace, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    Text(a.detail, fontSize = 11.5.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
        }

        item {
            Card(
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline.copy(alpha = 0.5f)),
                shape = RoundedCornerShape(16.dp)
            ) {
                Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("Customizable Compute Laboratory", fontWeight = FontWeight.SemiBold, fontSize = 15.sp)
                    Text("Execution Profile (${nanoConfig.profile})", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    LazyRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        items(NanoFusionEngine.executionProfiles) { p ->
                            FilterChip(
                                selected = nanoConfig.profile == p,
                                onClick = { onUpdateConfig(nanoConfig.copy(profile = p)) },
                                label = { Text(p, fontSize = 11.5.sp) }
                            )
                        }
                    }
                    Text("CPU Threads (target future llama.cpp): ${nanoConfig.cpuThreads} / ${hw.cpuCores}", fontSize = 12.sp, fontFamily = FontFamily.Monospace)
                    Slider(
                        value = nanoConfig.cpuThreads.toFloat(),
                        onValueChange = { onUpdateConfig(nanoConfig.copy(cpuThreads = it.toInt().coerceIn(1, hw.cpuCores.coerceAtLeast(1)))) },
                        valueRange = 1f..hw.cpuCores.coerceAtLeast(1).toFloat(),
                        steps = (hw.cpuCores - 2).coerceAtLeast(0)
                    )
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        listOf(1024, 2048, 4096).forEach { ctxLen ->
                            FilterChip(
                                selected = nanoConfig.contextLength == ctxLen,
                                onClick = { onUpdateConfig(nanoConfig.copy(contextLength = ctxLen)) },
                                label = { Text("${ctxLen / 1024}K ctx") }
                            )
                        }
                    }
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                        Text("Thermal Auto-Throttle", fontSize = 13.sp)
                        Switch(
                            checked = nanoConfig.thermalAutoThrottle,
                            onCheckedChange = { onUpdateConfig(nanoConfig.copy(thermalAutoThrottle = it)) }
                        )
                    }
                }
            }
        }

        item {
            Text("Mobile Model Library (Not Bundled)", fontWeight = FontWeight.SemiBold, fontSize = 15.sp)
        }
        items(nanoProfiles, key = { it.id }) { c ->
            Card(
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline.copy(alpha = 0.5f)),
                shape = RoundedCornerShape(14.dp)
            ) {
                Row(
                    Modifier.fillMaxWidth().padding(14.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Column(Modifier.weight(1f)) {
                        Text(c.id, fontWeight = FontWeight.SemiBold, fontFamily = FontFamily.Monospace, fontSize = 13.5.sp)
                        Text("${c.sizeMb} MB · ${c.runtime}", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                    Surface(
                        color = MaterialTheme.colorScheme.surfaceVariant,
                        shape = RoundedCornerShape(8.dp)
                    ) {
                        Text(
                            c.status.replace('_', ' '),
                            Modifier.padding(horizontal = 8.dp, vertical = 4.dp),
                            fontSize = 10.5.sp,
                            fontFamily = FontFamily.Monospace,
                            color = MaterialTheme.colorScheme.primary
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun MoreScreen(
    guardian: GuardianSnapshot?,
    health: LaptopHealth,
    pairingToken: String,
    darkMode: Boolean,
    dynamicColor: Boolean,
    onSaveToken: (String) -> Unit,
    onToggleDark: (Boolean) -> Unit,
    onToggleDynamic: (Boolean) -> Unit
) {
    var tokenInput by remember(pairingToken) { mutableStateOf(pairingToken) }
    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        item {
            Card(
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline.copy(alpha = 0.5f)),
                shape = RoundedCornerShape(16.dp)
            ) {
                Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("Secure Pairing (Android Keystore AES-GCM)", fontWeight = FontWeight.SemiBold, fontSize = 14.sp)
                    Text(
                        "Endpoint locked to 127.0.0.1:8787 (ADB reverse). Token is encrypted with Android Keystore.",
                        fontSize = 12.sp,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    OutlinedTextField(
                        value = tokenInput,
                        onValueChange = { tokenInput = it },
                        modifier = Modifier.fillMaxWidth(),
                        label = { Text("Bearer Pairing Token") },
                        visualTransformation = PasswordVisualTransformation(),
                        singleLine = true,
                        shape = RoundedCornerShape(12.dp)
                    )
                    Button(onClick = { onSaveToken(tokenInput) }, shape = RoundedCornerShape(10.dp)) {
                        Text("Save Encrypted & Connect")
                    }
                }
            }
        }
        item {
            Card(
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline.copy(alpha = 0.5f)),
                shape = RoundedCornerShape(16.dp)
            ) {
                Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("Appearance (Material You)", fontWeight = FontWeight.SemiBold, fontSize = 14.sp)
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                        Text("Dark Theme", fontSize = 13.5.sp)
                        Switch(checked = darkMode, onCheckedChange = onToggleDark)
                    }
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                        Text("Wallpaper Dynamic Color", fontSize = 13.5.sp)
                        Switch(checked = dynamicColor, onCheckedChange = onToggleDynamic)
                    }
                }
            }
        }
        item {
            Card(
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline.copy(alpha = 0.5f)),
                shape = RoundedCornerShape(16.dp)
            ) {
                Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text("Guardian & Security Boundary", fontWeight = FontWeight.SemiBold, fontSize = 14.sp)
                    Text("Strict OS Sandbox: Disabled (honest)", fontSize = 12.sp, color = Color(0xFFFBBF24))
                    Text("Cleartext Network: Loopback-only (127.0.0.1)", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    Text("Backup Allowed: false", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    Text("Bridge Status: ${if (health.online) "Online" else "Offline"}", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    if (guardian != null) {
                        Text(
                            "Swap: ${guardian.swapUsedMib} MiB · Btrfs errs: ${guardian.btrfsCorruptionErrs} · Warnings: ${guardian.warnings.size}",
                            fontSize = 12.sp,
                            fontFamily = FontFamily.Monospace,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                }
            }
        }
    }
}
