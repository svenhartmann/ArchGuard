package shop
import org.springframework.jdbc.core.JdbcTemplate
class OrderRepository(private val jdbc: JdbcTemplate) {
    private companion object {
        const val COUNT = "SELECT count(*) FROM orders"
        val OPEN: String =
            """
            SELECT id FROM carts
             WHERE state = :state
            """.trimIndent()
    }

    fun load() {
        jdbc.queryForObject(COUNT, Long::class.java)
        jdbc.query(OPEN) { rs, _ -> rs.getLong(1) }
        jdbc.update(
            """
            |DELETE FROM items
            |WHERE id = ?
            """.trimMargin(),
            1,
        )
    }
}
