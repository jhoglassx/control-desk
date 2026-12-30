package com.controldesk.app.util

import kotlinx.cinterop.ExperimentalForeignApi
import platform.CoreGraphics.CGRectMake
import platform.CoreGraphics.CGSizeMake
import platform.Foundation.NSData
import platform.UIKit.UIColor
import platform.UIKit.UIGraphicsImageRenderer
import platform.UIKit.UIGraphicsImageRendererFormat
import platform.UIKit.UIImageJPEGRepresentation
import platform.UIKit.UIImagePNGRepresentation
import platform.UIKit.UIRectFill
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

@OptIn(ExperimentalForeignApi::class)
class KeyPictureTest {
    /** Red sides around a blue centre. */
    private fun wide(opaque: Boolean) = UIGraphicsImageRenderer(
        CGSizeMake(1200.0, 600.0),
        UIGraphicsImageRendererFormat().apply { scale = 1.0; this.opaque = opaque },
    ).imageWithActions {
        UIColor.redColor.setFill()
        UIRectFill(CGRectMake(0.0, 0.0, 1200.0, 600.0))
        UIColor.blueColor.setFill()
        UIRectFill(CGRectMake(290.0, 0.0, 620.0, 600.0))
    }

    @Test
    fun picturesBecomeSmallSquaresOfTheirCentre() {
        listOf(UIImageJPEGRepresentation(wide(true), 0.9)!!, UIImagePNGRepresentation(wide(false))!!).forEach { file ->
            val text = assertNotNull(keyPicture(file))
            assertTrue(text.length < 40_000)
            val picture = assertNotNull(decodeBase64Image(text))
            assertEquals(KEY_PICTURE_SIZE to KEY_PICTURE_SIZE, picture.width to picture.height)
            val pixels = IntArray(picture.width * picture.height).also { picture.readPixels(it) }
            assertTrue(pixels.all { it and 0xff > 200 && (it shr 16 and 0xff) < 60 }, "only the blue centre stays")
        }
        assertNull(keyPicture(NSData()))
    }
}
