package ch.familyalbum

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class SvgTest {
    @Test
    fun `drawings are told from photos`() {
        for (text in listOf("<svg xmlns='x'/>", "\uFEFF<?xml version=\"1.0\"?>\n<!-- Inkscape -->\n<svg\n width='1'>", "<svg:svg xmlns:svg='x'>")) assertTrue(text, isDrawing(text.toByteArray()))
        for (text in listOf("", "<html><p>svg</p></html>", "the <svg> tag", "\u00FF\u00D8\u00FF <svg>")) assertFalse(text, isDrawing(text.toByteArray()))
        assertFalse(isDrawing(byteArrayOf(-1, -40, -1, -32, 0, 16)))
    }
}
