package shop;

import java.sql.Connection;
import org.springframework.jdbc.core.JdbcTemplate;
class OrderRepository {
    private static final String INSERT_ITEM =
            "INSERT INTO items (id, order_id) VALUES (?, ?)";

    private static final String OPEN = """
            SELECT o.id
              FROM orders o
             WHERE o.state = :state
            """;

    void save(Connection conn, JdbcTemplate jdbc) throws Exception {
        String sql =
                "UPDATE orders SET state = 'X' WHERE id = ?";
        jdbc.update(sql, 1);
        jdbc.update(INSERT_ITEM, 1, 2);
        jdbc.query(OPEN, mapper);
        conn.prepareStatement("DELETE FROM carts WHERE id = ?");
    }
}
