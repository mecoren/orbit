package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.AttachmentLimits
import org.junit.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** 附件上限对齐 Flutter：单任务 20 个 / 50MB、单文件 50MB。 */
class AttachmentLimitsTest {
    @Test
    fun allowsUpToFiftyMbSingleAndTaskTotal() {
        assertTrue(AttachmentLimits.canAdd(0, 0, AttachmentLimits.MAX_SINGLE_BYTES))
        assertTrue(AttachmentLimits.canAdd(19, 0, 1024))
        assertFalse(AttachmentLimits.canAdd(20, 0, 1024))
        assertFalse(AttachmentLimits.canAdd(0, 0, AttachmentLimits.MAX_SINGLE_BYTES + 1))
        assertFalse(AttachmentLimits.canAdd(0, AttachmentLimits.MAX_SINGLE_BYTES, 1))
        assertTrue(AttachmentLimits.canAdd(1, 25L * 1024 * 1024, 25L * 1024 * 1024))
    }
}
