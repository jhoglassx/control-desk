package com.controldesk.domain.model

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

class DeckTest {
    private val folder = DeckAction(DeckActionType.FOLDER)
    private fun profile() = DeckProfile("p", "P", pages = listOf(DeckPage("main")))

    @Test
    fun removingAFolderKeyRemovesEverythingInsideButNothingElse() {
        val first = profile().withKey("main", DeckKey(0, "Jogos", actions = listOf(folder)))
        val outer = first.page("main")!!.keyAt(0)!!.actions.single().value
        assertEquals("Jogos", first.page(outer)?.name)
        val nested = first.withKey(outer, DeckKey(1, "Dentro", actions = listOf(folder)))
        val inner = nested.page(outer)!!.keyAt(1)!!.actions.single().value
        assertNotNull(nested.page(inner))

        val renamed = nested.withKey("main", nested.page("main")!!.keyAt(0)!!.copy(title = "Trabalho"))
        assertEquals("Trabalho", renamed.page(outer)?.name)
        assertEquals(1, renamed.page(outer)?.keys?.size, "editing the key keeps the folder")

        assertEquals(listOf("main"), renamed.withoutKey("main", 0).pages.map { it.id })
    }

    @Test
    fun keysMoveToEmptyAndOccupiedPositions() {
        val keys = listOf(DeckKey(0, "a"), DeckKey(1, "b"))
        val profile = DeckProfile("p", "P", pages = listOf(DeckPage("main", keys = keys)))
        val swapped = profile.swap("main", 0, 1).page("main")!!
        assertEquals("b" to "a", swapped.keyAt(0)?.title to swapped.keyAt(1)?.title)
        val moved = profile.swap("main", 0, 9).page("main")!!
        assertNull(moved.keyAt(0))
        assertEquals("a", moved.keyAt(9)?.title)
        assertEquals(1, profile.swap("main", 0, 9).copy(columns = 2, rows = 3).hiddenKeys)
    }

    @Test
    fun foldersOpenedByHoldingAreKeptToo() {
        val saved = profile().withKey("main", DeckKey(0, "Jogos", hold = listOf(folder)))
        val id = saved.page("main")!!.keyAt(0)!!.hold.single().value
        assertEquals("Jogos", saved.withNewPage().withKey("main", DeckKey(1, "x")).page(id)?.name)
        assertNull(saved.withoutKey("main", 0).page(id))
    }

    @Test
    fun oneMainPageAlwaysRemains() {
        assertEquals(1, profile().withoutPage("main").mainPages.size)
        assertEquals(1, profile().withNewPage().withoutPage("main").mainPages.size)
    }

    @Test
    fun incompleteActionsAreRefused() {
        fun ok(type: String, value: String) = DeckAction(type, value).validationError() == null
        assertEquals(listOf(false, true, false), listOf("ftp://a", "https://a.com/x", "https://").map { ok(DeckActionType.WEBSITE, it) })
        assertEquals(listOf(false, false, true), listOf("", "primary+", "primary+c").map { ok(DeckActionType.KEYS, it) })
        assertEquals(listOf(false, true, false), listOf("0", "500", "30001").map { ok(DeckActionType.DELAY, it) })
        assertNotNull(DeckKey(0).validationError())
        assertNotNull(DeckKey(0, actions = List(2) { DeckAction(DeckActionType.DELAY, "20000") }).validationError())
        assertNull(DeckProfile.starter().pages.single().keys.firstNotNullOfOrNull { it.validationError() })
    }

    @Test
    fun alternatingKeysNeedBothSidesAndKeepTheirFolders() {
        val folder = listOf(DeckAction(DeckActionType.FOLDER))
        val key = DeckKey(0, "A", actions = listOf(DeckAction(DeckActionType.STOP_SOUNDS)), next = DeckNext("n", "B"))
        assertTrue(key.validationError().orEmpty().startsWith("Para alternar"))
        val saved = profile().withKey("main", key.withActions(DeckPress.NEXT_TAP, folder))
        assertEquals(2, saved.pages.size)
        val shown = saved.page("main")!!.keyAt(0)!!.showing(true)
        assertEquals("B", shown.title)
        assertEquals(DeckActionType.FOLDER, shown.actions.single().type)
        assertEquals("A", key.withLook(true, DeckKey(0, "C")).title)
        assertEquals(1, saved.withKey("main", key.copy(next = null)).pages.size)
    }

    @Test
    fun anApplicationIsFoundByFileThenByName() {
        val a = profile().copy(id = "a", apps = listOf(DeckApp("Word", "C:\\Menu\\Word.lnk")))
        val b = profile().copy(id = "b", apps = listOf(DeckApp("Outro", "/Applications/Word.app")))
        assertEquals("b", listOf(a, b).linkedTo("Word", "/applications/word.app/")?.id)
        assertEquals("a", listOf(a, b).linkedTo("word", null)?.id)
        assertEquals(null, listOf(a, b, profile()).linkedTo("Excel", ""))
    }

    @Test
    fun suspendingComesLastOnTheComputer() {
        val sleep = DeckAction(DeckActionType.SYSTEM, SystemCommand.SLEEP)
        val lock = DeckAction(DeckActionType.SYSTEM, SystemCommand.LOCK)
        val page = DeckAction(DeckActionType.NEXT_PAGE)
        assertEquals("Suspender precisa ser a última ação.", DeckKey(0, actions = listOf(sleep, lock)).validationError())
        assertEquals(null, DeckKey(0, actions = listOf(lock, sleep, page)).validationError())
        assertEquals(null, DeckKey(0, actions = listOf(sleep, lock), random = setOf(DeckPress.TAP)).validationError())
    }

    @Test
    fun anExportedProfileComesBackAsAnotherOne() {
        val timer = DeckAction(DeckActionType.TIMER, "60", extra = "t")
        val original = DeckProfile.starter("Jogos / TV").let { profile ->
            profile.withKey(
                profile.pages.single().id,
                DeckKey(
                    9,
                    "Pasta",
                    photo = "abc",
                    actions = listOf(DeckAction(DeckActionType.FOLDER)),
                    hold = listOf(timer, DeckAction(DeckActionType.PROFILE, profile.id)),
                    next = DeckNext("n", actions = listOf(DeckAction(DeckActionType.WEBSITE, "https://a.b"))),
                ),
            )
        }
        assertEquals("Jogos _ TV.controldesk.json", original.fileName)
        val read = profileFromFile(original.toFileText()).getOrThrow()
        assertEquals(original, read)

        val copy = read.renewed()
        val ids = { p: DeckProfile -> p.pages.map { it.id } + p.id }
        assertTrue((ids(copy) intersect ids(original).toSet()).isEmpty())
        val key = copy.mainPages.single().keyAt(9)!!
        assertEquals("abc", key.photo)
        val folder = copy.page(key.actions.single().value)!!
        assertEquals(copy.mainPages.single().id, folder.parentId)
        assertEquals(copy.id, key.hold.last().value)
        assertTrue(key.timer!!.extra !in listOf("t", "") && key.next!!.id != "n")
        assertEquals("https://a.b", key.next!!.actions.single().value)
    }

    @Test
    fun filesThatAreNotProfilesAreRefused() {
        fun message(text: String) = profileFromFile(text).exceptionOrNull()?.message
        assertEquals("Este arquivo não é um perfil do Control Desk.", message("foto"))
        assertEquals("Este arquivo não é um perfil do Control Desk.", message("{}"))
        assertEquals("Este perfil é de uma versão mais nova. Atualize o app.", message("""{"format":"control-desk-profile","version":2}"""))
        assertEquals("Este arquivo está danificado.", message("""{"format":"control-desk-profile","version":1,"profile":{"id":"a","name":"b"}}"""))
        val odd = """{"format":"control-desk-profile","version":1,"new":1,"profile":{"id":"a","name":" ","columns":99,"rows":-1,
            "pages":[{"id":"p","keys":[{"slot":-1},{"slot":0},{"slot":0}]},{"id":"p"},{"id":"f","parentId":"x"}]}}"""
        val profile = profileFromFile(odd).getOrThrow().renewed()
        assertEquals(listOf<Any>("Perfil", 6, 1), listOf<Any>(profile.name, profile.columns, profile.rows))
        assertEquals(listOf(0), profile.pages.single().keys.map { it.slot })
    }

    @Test
    fun aHostileFileNeitherFreezesNorLeavesLostFolders() {
        val emoji = "\uD83D\uDE00"
        fun chain(count: Int) = DeckProfile(
            "a",
            emoji.repeat(30),
            pages = listOf(DeckPage("main")) + (0 until count).map { n ->
                DeckPage("p$n", parentId = "p${n - 1}", keys = listOf(DeckKey(0, actions = listOf(DeckAction(DeckActionType.FOLDER, "p${n + 1}")))))
            },
        ).toFileText()
        assertEquals("Este perfil tem páginas demais.", profileFromFile(chain(5_000)).exceptionOrNull()?.message)
        val profile = profileFromFile(chain(199)).getOrThrow().renewed()
        assertEquals(1, profile.pages.size)
        assertEquals(emoji.repeat(20), profile.name)
        assertEquals(emoji, emoji.repeat(2).takeWhole(3))
    }

    @Test
    fun httpRequestsAreChecked() {
        fun error(url: String, http: DeckHttp = DeckHttp()) = DeckAction(DeckActionType.HTTP, url, http.toExtra()).validationError()
        val full = DeckHttp("POST", listOf("Authorization: Bearer a:b"), "{\"on\":true}")
        assertEquals(null, error("http://casa.local:8123/api", full))
        assertEquals(null, error("https://u:p@casa.local:8123?x=@"))
        assertEquals(full, DeckHttp.from(full.toExtra()))
        assertEquals("", DeckHttp().toExtra())
        for (url in listOf("ftp://a", "http://a b", "http://:80", "http://?x", "http://u:p@/")) assertTrue(error(url) != null, url)
        for (line in listOf("Bearer abc", ": x", "Nome ruim: x", "Ação: x", "A: b\tc", "A: " + "é".repeat(2_048))) {
            assertTrue(error("http://a", DeckHttp(headers = listOf(line))) != null, line)
        }
        assertTrue(error("http://a", DeckHttp(body = "é".repeat(8_193))) != null)
    }
}
