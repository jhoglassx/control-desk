package com.controldesk.data.storage

class MemoryFileStore : FileStore {
    private val files = mutableMapOf<String, String>()

    override fun readText(name: String): String? = files[name]

    override fun writeText(name: String, content: String) {
        files[name] = content
    }
}
