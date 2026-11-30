import org.springframework.jdbc.core.JdbcTemplate; class R {
    @Update(value = ["UPDATE a",
                     "SET x = 1"])
    fun a()
    @Select(["SELECT * FROM b"])
    fun b()
}
