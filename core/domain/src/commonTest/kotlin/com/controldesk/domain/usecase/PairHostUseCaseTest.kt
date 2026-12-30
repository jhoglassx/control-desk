package com.controldesk.domain.usecase

import com.controldesk.domain.model.OsType
import com.controldesk.domain.model.PairedHost
import com.controldesk.testing.FakeHostPreferences
import com.controldesk.testing.FakePairHostRemote
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class PairHostUseCaseTest {
    @Test
    fun rejectsEmptyName() = runTest {
        val useCase = PairHostUseCase(FakePairHostRemote(), FakeHostPreferences())
        val result = useCase("", "10.0.2.2", "8741", "123456", OsType.MACOS)
        assertTrue(result.isFailure)
    }

    @Test
    fun pairsAndSavesToken() = runTest {
        val prefs = FakeHostPreferences()
        val useCase = PairHostUseCase(FakePairHostRemote(token = "tok"), prefs)
        val result = useCase("Mac Mini", "10.0.2.2", "8741", "123456", OsType.MACOS).getOrThrow()
        assertEquals("10.0.2.2:8741", result.id)
        assertEquals("tok", result.token)
        assertEquals(1, prefs.getHosts().size)
    }

    @Test
    fun pairingAgainKeepsTheComputer() = runTest {
        val previous = PairedHost("10.0.2.2:8741", "Mac", "10.0.2.2", 8741, OsType.MACOS, 3, "first")
        val prefs = FakeHostPreferences(listOf(previous))
        val again = PairHostUseCase(FakePairHostRemote("second"), prefs)("Mac", "10.0.2.2", "8741", "654321", OsType.MACOS).getOrThrow()
        assertEquals(previous.copy(token = "second"), again)
        assertEquals(listOf(again), prefs.getHosts())
    }

    @Test
    fun pairingAgainAtAnotherAddressKeepsTheComputer() = runTest {
        val previous = PairedHost("10.0.2.2:8741", "Mac", "10.0.2.2", 8741, OsType.MACOS, 0, "first")
        val prefs = FakeHostPreferences(listOf(previous))
        val remote = FakePairHostRemote("second").apply { computers["10.0.2.9"] = setOf("first", "second") }
        val again = PairHostUseCase(remote, prefs)("Mac", "10.0.2.9", "8741", "654321", OsType.MACOS).getOrThrow()
        assertEquals(previous.copy(host = "10.0.2.9", token = "second"), again)
        assertEquals(listOf(again), prefs.getHosts())
    }

    @Test
    fun aNewComputerAtAnAddressLeftByAnotherIsNotMistakenForIt() = runTest {
        val moved = PairedHost("10.0.2.2:8741", "Mac", "10.0.2.9", 8741, OsType.MACOS, 0, "mac")
        val prefs = FakeHostPreferences(listOf(moved))
        val pc = PairHostUseCase(FakePairHostRemote("pc"), prefs)("PC", "10.0.2.2", "8741", "654321", OsType.WINDOWS).getOrThrow()
        assertEquals("10.0.2.2:8741-2", pc.id)
        assertEquals(listOf(moved, pc), prefs.getHosts())
    }

    @Test
    fun aNewComputerWithTheAddressOfOneThatIsOffDoesNotReplaceIt() = runTest {
        val off = PairedHost("10.0.2.2:8741", "Mac", "10.0.2.2", 8741, OsType.MACOS, 0, "mac")
        val prefs = FakeHostPreferences(listOf(off))
        val pc = PairHostUseCase(FakePairHostRemote("pc"), prefs)("PC", "10.0.2.2", "8741", "654321", OsType.WINDOWS).getOrThrow()
        assertEquals(listOf(off, pc), prefs.getHosts())
    }
}
