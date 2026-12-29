package com.controldesk.data.storage

interface FileStore {
    fun readText(name: String): String?
    fun writeText(name: String, content: String)
}
