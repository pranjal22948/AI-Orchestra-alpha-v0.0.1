package dev.aiorchestra.mobile.data

import android.content.ContentValues
import android.content.Context
import android.database.sqlite.SQLiteDatabase
import android.database.sqlite.SQLiteOpenHelper
import org.json.JSONArray
import org.json.JSONObject

data class MemoryRecord(
    val id: Long,
    val kind: String,        // note | fact | preference | reminder | experience
    val content: String,
    val provenance: String,  // verified_fact | user_statement | model_inference
    val createdAtMs: Long
)

/**
 * Local-only SQLite + FTS5 personal memory store (Project JARVIS Infinity Wave 7).
 * Never transmits personal data externally; distinguishes verified facts from
 * user statements and model-generated inferences.
 */
class LocalMemoryDb(context: Context) : SQLiteOpenHelper(context, "orchestra_jarvis_memory.db", null, 1) {

    override fun onCreate(db: SQLiteDatabase) {
        db.execSQL(
            """
            CREATE TABLE memories (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                kind TEXT NOT NULL,
                content TEXT NOT NULL,
                provenance TEXT NOT NULL,
                created_at INTEGER NOT NULL
            )
            """.trimIndent()
        )
        runCatching {
            db.execSQL("CREATE VIRTUAL TABLE memories_fts USING fts5(content, content='memories', content_rowid='id')")
        }
    }

    override fun onUpgrade(db: SQLiteDatabase, oldVersion: Int, newVersion: Int) = Unit

    fun addMemory(kind: String, content: String, provenance: String): Long {
        val clean = content.trim().take(2048)
        if (clean.isEmpty()) return -1L
        val db = writableDatabase
        // Lightweight deduplication
        db.rawQuery("SELECT id FROM memories WHERE LOWER(content) = LOWER(?) LIMIT 1", arrayOf(clean)).use { c ->
            if (c.moveToFirst()) return c.getLong(0)
        }
        val cv = ContentValues().apply {
            put("kind", kind)
            put("content", clean)
            put("provenance", provenance)
            put("created_at", System.currentTimeMillis())
        }
        val id = db.insert("memories", null, cv)
        if (id > 0) {
            runCatching {
                db.execSQL("INSERT INTO memories_fts(rowid, content) VALUES (?, ?)", arrayOf(id, clean))
            }
        }
        return id
    }

    fun listRecent(limit: Int = 50): List<MemoryRecord> {
        val out = mutableListOf<MemoryRecord>()
        readableDatabase.rawQuery(
            "SELECT id, kind, content, provenance, created_at FROM memories ORDER BY created_at DESC LIMIT ?",
            arrayOf(limit.coerceIn(1, 200).toString())
        ).use { c ->
            while (c.moveToNext()) {
                out.add(MemoryRecord(c.getLong(0), c.getString(1), c.getString(2), c.getString(3), c.getLong(4)))
            }
        }
        return out
    }

    fun search(query: String, limit: Int = 20): List<MemoryRecord> {
        val q = query.trim()
        if (q.isEmpty()) return listRecent(limit)
        val out = mutableListOf<MemoryRecord>()
        val ftsOk = runCatching {
            val safe = q.replace(Regex("[^a-zA-Z0-9\\s]"), " ").trim()
            if (safe.isEmpty()) return@runCatching false
            readableDatabase.rawQuery(
                """
                SELECT m.id, m.kind, m.content, m.provenance, m.created_at
                FROM memories_fts f JOIN memories m ON m.id = f.rowid
                WHERE memories_fts MATCH ?
                ORDER BY m.created_at DESC LIMIT ?
                """.trimIndent(),
                arrayOf("$safe*", limit.toString())
            ).use { c ->
                while (c.moveToNext()) {
                    out.add(MemoryRecord(c.getLong(0), c.getString(1), c.getString(2), c.getString(3), c.getLong(4)))
                }
            }
            true
        }.getOrDefault(false)
        if (!ftsOk || out.isEmpty()) {
            out.clear()
            readableDatabase.rawQuery(
                "SELECT id, kind, content, provenance, created_at FROM memories WHERE content LIKE ? ORDER BY created_at DESC LIMIT ?",
                arrayOf("%$q%", limit.toString())
            ).use { c ->
                while (c.moveToNext()) {
                    out.add(MemoryRecord(c.getLong(0), c.getString(1), c.getString(2), c.getString(3), c.getLong(4)))
                }
            }
        }
        return out
    }

    fun deleteMemory(id: Long): Boolean {
        val db = writableDatabase
        val n = db.delete("memories", "id = ?", arrayOf(id.toString()))
        if (n > 0) {
            runCatching { db.execSQL("DELETE FROM memories_fts WHERE rowid = ?", arrayOf(id)) }
        }
        return n > 0
    }

    fun exportJson(): String {
        val arr = JSONArray()
        listRecent(200).forEach { m ->
            arr.put(
                JSONObject()
                    .put("id", m.id)
                    .put("kind", m.kind)
                    .put("content", m.content)
                    .put("provenance", m.provenance)
                    .put("created_at", m.createdAtMs)
            )
        }
        return arr.toString(2)
    }

    fun count(): Int {
        readableDatabase.rawQuery("SELECT COUNT(*) FROM memories", null).use { c ->
            return if (c.moveToFirst()) c.getInt(0) else 0
        }
    }
}
