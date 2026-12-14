package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

private class RelationStorage(var text: String? = null) : OrbitStorage {
    override fun read(): String? = text
    override fun write(text: String) { this.text = text }
}

/** 任务关联：单向可见、拒绝自/重复、软删、随同步合并、彻底删除清理。 */
class RelationTest {
    private fun repo(): OrbitRepository =
        OrbitRepository(RelationStorage(Json.encodeToString(OrbitData.serializer(), OrbitData())))

    private fun OrbitRepository.makeTask(title: String): Long = createTask(TaskDraft(title = title))

    @Test
    fun addRelationIsOutboundOnlyAndGuardsSelfAndDuplicates() {
        val repo = repo()
        val a = repo.makeTask("任务 A")
        val b = repo.makeTask("任务 B")
        assertTrue(repo.addRelation(a, b))
        assertEquals(1, repo.relationCount(a))
        assertEquals(0, repo.relationCount(b))
        assertEquals(b, repo.relationsOf(a).single().otherTaskId)
        // 自关联 / 同向重复均拒绝
        assertFalse(repo.addRelation(a, a))
        assertFalse(repo.addRelation(a, b))
        // 反向边合法（Flutter 无反向守卫）
        assertTrue(repo.addRelation(b, a))
    }

    @Test
    fun deleteRelationKeepsTombstoneAndHidesFromCount() {
        val repo = repo()
        val a = repo.makeTask("任务 A")
        val b = repo.makeTask("任务 B")
        repo.addRelation(a, b)
        val relation = repo.relationsOf(a).single()
        repo.deleteRelation(relation.id)
        assertEquals(0, repo.relationCount(a))
        assertNull(repo.relationsOf(a).firstOrNull())
        val stored = repo.data.relations.single()
        assertTrue(stored.deletedAt != null)
        assertEquals(relation.id, stored.id)
    }

    @Test
    fun purgingEitherTaskRemovesRelation() {
        val repo = repo()
        val a = repo.makeTask("任务 A")
        val b = repo.makeTask("任务 B")
        repo.addRelation(a, b)
        repo.purgeTask(b)
        assertTrue(repo.data.relations.isEmpty())
    }

    @Test
    fun mergeUnionsRelationsAndPrefersNewerTombstone() {
        val localStorage = RelationStorage(Json.encodeToString(OrbitData.serializer(), OrbitData()))
        val repo = OrbitRepository(localStorage)
        val a = repo.makeTask("任务 A")
        val b = repo.makeTask("任务 B")
        repo.addRelation(a, b)
        val relation = repo.data.relations.single()

        val remote = repo.data.copy(
            relations = listOf(relation.copy(updatedAt = relation.updatedAt + 5, deletedAt = relation.updatedAt + 5)),
        )
        repo.mergeFromRemote(remote)
        assertEquals(0, repo.relationCount(a))
        assertEquals(1, repo.data.relations.size)

        // 远端新增边同样并集进来
        val remoteNew = repo.data.copy(
            relations = repo.data.relations + relation.copy(
                id = relation.id + 100,
                uuid = "relation-remote",
                taskId = b,
                otherTaskId = a,
            ),
        )
        repo.mergeFromRemote(remoteNew)
        assertEquals(2, repo.data.relations.size)
        assertEquals(1, repo.relationCount(b))
    }

    @Test
    fun relationsRoundTripThroughJson() {
        val repo = repo()
        val a = repo.makeTask("任务 A")
        val b = repo.makeTask("任务 B")
        repo.addRelation(a, b, "blocks")
        val json = Json.encodeToString(OrbitData.serializer(), repo.data)
        val restored = Json.decodeFromString(OrbitData.serializer(), json)
        val relation = restored.relations.single()
        assertEquals("blocks", relation.relationType)
        assertEquals(b, relation.otherTaskId)
    }
}
