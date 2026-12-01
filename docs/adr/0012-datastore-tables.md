# ADR 0012: Datastore tables from the services' own source

- **Status:** accepted
- **Date:** 2026-11-18

## Context

The service topology finds datastores from static configuration and reports
two services on the same datastore and database name as a *shared database*,
on the same server only as a *shared server*. Both say nothing about whether
the services touch the same data. Two services with their own tables in one
database are a deployment choice; two services writing the same table are a
coupling an architect wants to see. The README said "Tables are not
analyzed".

## Decision

1. `service_tables` (engine) reads the source below each service's build
   context, or its project directory when there is none. Files below another
   service nested in that directory, test paths and excluded directories
   (`target`, `node_modules`, `build`, …) do not count. It recognizes:
   - C# EF Core: `DbSet<T> Name` (table `Name` by convention), `[Table("x")]`,
     `.ToTable("x")` (both override the `DbSet` name of their entity) and
     migration `CreateTable(name: "x")`.
   - Java/Kotlin JPA and TypeScript TypeORM: `@Entity` classes, named by
     `@Table(name = "x")`, by the entity's own name argument, or by the class
     name in snake_case (Spring Boot's default naming). Spring Data
     repositories add nothing beyond their entities.
   - Python SQLAlchemy `__tablename__ = "x"`.
   - `CREATE TABLE` and `ALTER TABLE` in `.sql` files, which covers Flyway and
     Liquibase SQL migrations.
2. Names are lowercased without schema, quotes or brackets. A name that is not
   a literal (constant, variable, `${placeholder}`) is never guessed: it adds
   a diagnostic "Table name is not a literal" and marks the report incomplete.
3. `datastores.tables` lists each service's tables with file and line.
   A usage of a datastore with tables (not MongoDB, Redis, Cassandra,
   Elasticsearch, Neo4j, CouchDB) gets the service's tables in
   `usage.tables` only when it is the service's only such usage; with several,
   a diagnostic says the tables are not attributed.
4. A shared database whose services name a common table becomes scope `table`
   with `tables` listing the common ones. A shared database where every
   service has known tables, no gap, and no table repeats gets
   `disjoint_tables: true`. Otherwise the finding stays as before.
5. `archguard services` (text and JSON), the MCP `service_topology` tool
   (`shared_datastore_counts.table`, `totals.datastore_tables`) and the C4
   deployment and communication diagrams (datastore details, shown in the
   viewer and the desktop app) expose the result.

## Alternatives

- **Parse SQL queries and ORM calls** to find tables a service reads or
  writes. More precise about use, but query strings are often built at run
  time; the cost is a SQL parser per dialect. Rejected for now.
- **Use full language parsers** (Roslyn, javaparser) for entity mappings.
  More exact for unusual layouts, but the patterns above are literal and a
  text scan finds them without new dependencies.
- **Guess names from configuration** (`spring.jpa.properties`, environment
  variables). Rejected: a guessed table could create a false shared-table
  finding.

## Consequences

- A shared table is evidence from mappings and migrations, not proof of
  runtime access; a mapped table may be unused.
- Schemas are dropped, so `a.orders` and `b.orders` count as one table.
- Convention-based names (DbSet property, entity class) follow the default
  naming strategy; a custom naming strategy can produce different names.
- Liquibase XML/YAML changelogs, Django models and Go are not read; their
  services show no tables, and the finding then makes no table claim.

## History

- **2026-11-19:** Web viewer removed (user decision). The tables are
  shown by the desktop app and returned by `archguard services --format
  json` and MCP `service_topology`.
- **2026-11-28:** `.sql` files are read per statement with sqlparser (0.64),
  in the dialect of the service's only relational engine, otherwise generic.
  `ServiceTable` gains `schema`, `columns`, `primary_key` and `foreign_keys`
  (omitted from JSON when empty). `name` stays lowercase without schema. A
  statement sqlparser cannot read is a diagnostic with file and line; its
  table name still comes from the word scan. Shared tables: the schema counts
  only when both sides name one (`sales.items` and `items` are one table,
  `a.audit` and `b.audit` are two).
- **2026-11-28 (ticket 18):** String literals with SQL are read as table accesses
  (`datastores.accesses`: service, schema, table, mode `read` or `write`, evidence =
  line where the literal starts; omitted from JSON when empty). First reader: C#
  (`"…"`, `@"…"`, `"""…"""`, `$"…"`). Decision E4/E13, refined the same day after
  review: a literal never counts from the shape of its text (a sentence such as
  "Select a file from the list" parses as `SELECT a file FROM the list`). It counts
  only when sqlparser parses it completely as SELECT, INSERT, UPDATE, DELETE or MERGE
  (also behind `WITH`) with at least one table, and either
  (A) it sits in an SQL position: the argument of a known SQL API at the call's name
  position (the identifier before `(` after `.` or `new`, never a receiver or a
  variable), the first or a `sql:` / `commandText:` / `cmdText:` argument; or the
  initializer of a constant, local, field or property of the same file whose name is
  used as the first argument of such a call or in `CommandText = name` (one step, by
  identifier name, no flow analysis; such an initializer must start with a DML keyword
  or `WITH`); or
  (B) it starts with a DML keyword, parses, and ALL tables it names are listed in
  `datastores.tables` of some service (name without schema); one unknown table means no
  access and no diagnostic for that literal. Candidates keep only their tables, modes and
  line, at most 200 per file (counting named literals too); the file that reaches the limit
  gets one diagnostic ("More SQL-like strings than the limit of 200 in this file"), other
  files are unaffected.
  Outside (A) and (B) nothing is reported, and from text shape alone there is never an
  access nor a diagnostic. In an SQL position a literal that does not parse, is over
  16 KiB or nests too deep is "SQL string not read"; one built at run time (holes in
  `$"…"`, `+`) is "SQL string is built at run time" (at most 20 per file, then one
  line that more were left out). The dialect is the service's only relational engine,
  otherwise generic.
  Known SQL APIs for C# (each confirmed in the vendor source or docs):
  Dapper `SqlMapper` extension methods Query, QueryFirst, QueryFirstOrDefault,
  QuerySingle, QuerySingleOrDefault, QueryMultiple, QueryUnbufferedAsync, Execute,
  ExecuteScalar, ExecuteReader and the `…Async` forms, parameter `sql`, and
  `new CommandDefinition(commandText, …)`
  (https://github.com/DapperLib/Dapper, `Readme.md`, `Dapper/SqlMapper.cs`,
  `Dapper/SqlMapper.Async.cs`, `Dapper/CommandDefinition.cs`); ADO.NET
  `new <Type>(cmdText, …)` for an explicit list, no suffix pattern:
  SqlCommand (https://learn.microsoft.com/dotnet/api/microsoft.data.sqlclient.sqlcommand.-ctor and
  https://learn.microsoft.com/dotnet/api/system.data.sqlclient.sqlcommand.-ctor),
  OleDbCommand (https://learn.microsoft.com/dotnet/api/system.data.oledb.oledbcommand.-ctor),
  OdbcCommand (https://learn.microsoft.com/dotnet/api/system.data.odbc.odbccommand.-ctor),
  NpgsqlCommand (https://github.com/npgsql/npgsql, `src/Npgsql/NpgsqlCommand.cs`),
  MySqlCommand (https://github.com/mysql-net/MySqlConnector, `MySqlCommand.cs`),
  SqliteCommand (https://github.com/dotnet/efcore, `Microsoft.Data.Sqlite.Core/SqliteCommand.cs`).
  Not listed because not confirmed: OracleCommand, System.Data.SQLite `SQLiteCommand`,
  DB2Command; SnowflakeDbCommand takes its command text as the second argument. And
  `CommandText = …`, only as a member assignment or an object-initializer member
  (https://learn.microsoft.com/dotnet/api/system.data.common.dbcommand.commandtext);
  EF Core `FromSqlRaw`, `SqlQueryRaw`, `ExecuteSqlRaw(Async)` (string, `{0}` placeholders are
  parameters) and `FromSql`, `FromSqlInterpolated`, `SqlQuery`, `ExecuteSql(Async)`,
  `ExecuteSqlInterpolated(Async)` (`FormattableString`)
  (https://learn.microsoft.com/ef/core/querying/sql-queries,
  https://github.com/dotnet/efcore, `RelationalDatabaseFacadeExtensions.cs`).
  The holes of `$"…"` in the `FormattableString` methods are parameters by design, not
  run-time building: each is replaced by a parameter marker before parsing; in every
  other API a hole is run-time building. `{0}`-style placeholders count as parameters.
  Modes: the target of INSERT, UPDATE, DELETE, MERGE and `SELECT … INTO` is `write`
  (also behind `WITH`; T-SQL `UPDATE o … FROM orders o` and `DELETE o FROM orders o`
  resolve the alias to the table), every other table is `read`; CTE names, table
  functions, `#temp` and `@variable` are no tables; a table both read and written by one
  statement counts as written only.
  Procedure calls: a literal in an SQL position that is one identifier without
  whitespace (optionally schema-qualified, bracketed or quoted; brackets may hold spaces)
  or starts with `EXEC`, `EXECUTE` or `CALL` is a procedure call: no access, no
  diagnostic. `CommandType.StoredProcedure` is not read; the shape of the literal decides,
  so `Execute("orders")` is silent by design and `Execute("DELETE orders")` is parsed.
  Limits and known noise: only complete literals; same file only, one step; no data flow
  (a SQL text built elsewhere, a custom wrapper such as `_db.Run("…")` only through (B),
  i.e. only when it names a table known from entities, migrations or SQL files); ORM
  query builders and `sb.Append(…)` chains are not read; a literal that is prose in an
  SQL position (`Execute("Delete from cart?")`) is read as SQL or is the diagnostic "not
  read", because the name position says SQL; a
  `DELETE t WHERE …` without `FROM` is not read by sqlparser 0.64 (diagnostic); SQL-like
  strings outside (A) and (B) are silently not counted. Known false positive of (B):
  prose that is a complete statement over known tables only ("Delete from list" with a
  table `list`) counts as an access.
- **2026-11-28 (ticket 19):** Java, Kotlin and MyBatis mapper XML are read the same way.
  One name-position implementation serves C# and the JVM (a per-language table of API
  names). Literal forms: `"…"` and text blocks (escapes, `\` line continuation), Kotlin
  `"…"` and raw strings (`.trimIndent()` and `.trimMargin()` keep a literal constant);
  `+`, `.formatted(…)`, Kotlin `.format(…)`, `String.format(…)` / `MessageFormat.format(…)`
  as an argument of an SQL API and Kotlin templates (`$x`, `${…}`) are "built at run
  time"; `${…}` in any SQL text is text substitution (built at run time), `#{…}` and JDBC
  `?` are parameters; `{call …}` is no statement. Generic names (`query`, `update`,
  `execute`, `sql`) count only when the literal starts like a statement, so
  `map.update("key")` stays quiet. Known SQL APIs (each confirmed in the vendor docs):
  JDBC `Connection.prepareStatement`, `prepareCall` (a call, silent) and `Statement.execute`,
  `executeQuery`, `executeUpdate`, `addBatch`
  (https://docs.oracle.com/en/java/javase/21/docs/api/java.sql/java/sql/Connection.html,
  https://docs.oracle.com/en/java/javase/21/docs/api/java.sql/java/sql/Statement.html);
  Spring `JdbcOperations` / `NamedParameterJdbcOperations` (`query`, `queryForObject`,
  `queryForList`, `queryForMap`, `queryForRowSet`, `queryForStream`, `update`, `batchUpdate`,
  `execute`; `queryForStream` is listed on the named-parameter page only)
  (https://docs.spring.io/spring-framework/docs/current/javadoc-api/org/springframework/jdbc/core/JdbcOperations.html,
  https://docs.spring.io/spring-framework/docs/current/javadoc-api/org/springframework/jdbc/core/namedparam/NamedParameterJdbcOperations.html);
  Spring `JdbcClient.sql(String)`
  (https://docs.spring.io/spring-framework/docs/current/javadoc-api/org/springframework/jdbc/core/simple/JdbcClient.html);
  R2DBC `DatabaseClient.sql(String)`
  (https://docs.spring.io/spring-framework/docs/current/javadoc-api/org/springframework/r2dbc/core/DatabaseClient.html);
  JPA `EntityManager.createNativeQuery`
  (https://jakarta.ee/specifications/persistence/3.1/apidocs/jakarta.persistence/jakarta/persistence/EntityManager.html);
  Spring Data JPA `@Query(…, nativeQuery = true)` and `@NativeQuery` (the reference lists
  it as a composed annotation; the release that introduced it is not stated there)
  (https://docs.spring.io/spring-data/jpa/reference/jpa/query-methods.html); MyBatis
  `@Select`, `@Insert`, `@Update`, `@Delete`, a string or a string array joined by single
  spaces (https://mybatis.org/mybatis-3/java-api.html); JDBI `@SqlQuery`, `@SqlUpdate` and
  `Handle.createUpdate` (https://jdbi.org/). JPQL is not SQL: `EntityManager.createQuery` and
  `@Query` without `nativeQuery = true` are not read, not even as candidates for (B). JDBI's
  `Handle.createQuery` is not read because the name is the JPQL method's. Not read: jOOQ and
  Exposed (DSL, no literals), `@Query` of Spring Data JDBC / R2DBC (SQL by definition, but the
  annotation is the same name as the JPA one; no import check yet).
  MyBatis mapper XML: a file is read when its root element is `mapper` (prolog, comments and
  DOCTYPE are skipped; the file name does not matter); the text of `<select>`, `<insert>`,
  `<update>` and `<delete>` is SQL by definition, evidence is the line of the element,
  CDATA is text, `<sql>` fragments are not statements, `statementType="CALLABLE"` is
  silent. Dynamic SQL is not evaluated: any child element (`<if>`, `<choose>`, `<foreach>`,
  `<where>`, `<set>`, `<trim>`, `<include>`, `<bind>`) except `<selectKey>`, and `${…}`,
  make the statement "built at run time" (one diagnostic per statement). A mapper that
  does not parse is one diagnostic. `xml` is now a scanned extension with its own budget: XML files are counted apart from
  the sources, at most 5 000 per service, with its own diagnostic ("more than 5000 XML
  files; later ones are not checked for MyBatis mappers"); the source limit counts as
  before. A file that is no mapper costs one look at its prolog and gives no diagnostic; an
  XML file over 1 MiB is a diagnostic ("not read: larger than 1 MiB") only if its first 8 KiB
  show a `mapper` root, otherwise nothing and `complete` stays untouched.
  Review r1 (same day): names. DISTINCTIVE names exist only on SQL APIs and need nothing
  else: `prepareStatement`, `prepareCall`, `executeQuery`, `executeUpdate`, `addBatch`,
  `createNativeQuery`, `createUpdate`, `queryForObject`, `queryForList`, `queryForMap`,
  `queryForRowSet`, `queryForStream`, `batchUpdate`, and the annotations. GENERIC names are
  carried by ordinary non-SQL types too and are an SQL position only in a file that names a
  type of the API family (an `import` line, also `.*`, or a fully qualified use anywhere in
  the file; one search per file, no receiver names): `execute` with `org.springframework.jdbc.`,
  `java.sql.` or `javax.sql.`; `query` and `update` with `org.springframework.jdbc.`; `sql`
  with `org.springframework.jdbc.` (`JdbcClient`) or `org.springframework.r2dbc.`
  (`DatabaseClient`). Without it such a call is only a candidate for (B), never a diagnostic.
  With it the rules above apply, including that the literal starts like a statement. Known
  remaining noise: a class that imports `JdbcTemplate` and also passes messages to another
  type's `execute`/`query`/`update` (`bus.query("Select all orders from the queue")` reads a
  table `the`; a message that starts like DML and does not parse is "not read"). `name =
  value` is a named argument only in Kotlin calls and in annotation members; in C# only
  `name:` is.

- 2026-11-28, ticket 20 (Python, TypeScript/JavaScript, Go, PHP): same rule as C# and the
  JVM (a literal is an access only in the SQL position of a known API, also through a
  constant of the file used there once, or when all its tables are known). The files are
  masked by the shared lexers (`lang_python::mask`, `lang_ts_decl::mask` for TS/JS and Go,
  `lang_php::mask`; comments and string contents blanked, same offsets) and the literals
  are found between the remaining quotes. Hand-written: the triple-quote and adjacent-literal
  chain of Python, PHP heredoc/nowdoc, `${}` holes of template literals. Known limits of the
  shared lexers: regex literals in TS are not recognised; a Go raw string ending in a
  backslash and nested templates inside `${…}` shift the masking.
  Distinctive names (no import needed): Python `executescript`, `exec_driver_sql`,
  `read_sql`, `read_sql_query`, `RawSQL`; TS `$queryRawUnsafe`, `$executeRawUnsafe`,
  tags `$queryRaw`, `$executeRaw`; Go `NamedExec`, `NamedQuery`, `MustExec`, `Queryx`,
  `QueryRowx`, `Preparex` (and `…Context`); PHP `pg_query`, `pg_query_params`, `pg_prepare`,
  `mysqli_query`, `mysqli_real_query`, `mysqli_multi_query`, `mysqli_prepare`, `real_query`,
  `multi_query`, `executeQuery`, `executeStatement`, `fetchAllAssociative`,
  `fetchAssociative`, `fetchOne`, `createNativeQuery` (not `createQuery`: DQL), `get_results`,
  `get_row`, `get_var`. Generic names, an SQL position only when the file names the family
  (module line, matched as a line prefix; for PHP the text of the code): Python `execute`,
  `executemany` (`sqlite3`, `psycopg*`, `pymysql`, `MySQLdb`, `mysql.connector`, `pyodbc`,
  `oracledb`, `aiosqlite`, `databases`, `asyncpg`, `sqlalchemy`, `django.db`), `fetch`,
  `fetchrow`, `fetchval` (`asyncpg`), `raw` (`django.db`), `text` (`sqlalchemy`); TS `query`
  (`pg`, `mysql2`, `typeorm`, `sequelize`), `execute` (`mysql2`), `prepare`/`exec`
  (`better-sqlite3`, `sqlite3`), `run`/`all`/`get`/`each` (`sqlite3`), `raw` (`knex`),
  `unsafe` (`postgres`), tag `sql` (`postgres`, `@neondatabase/serverless`,
  `@prisma/client`); `import type` and `await import()` count as evidence, `import type`
  although it does not prove runtime use; Go `Query*`, `Exec*`, `Prepare*` (`database/sql`,
  `sqlx`, `pgx`; `Exec*` also `gorm.io/gorm`), `Get*`/`Select*` (`sqlx`), `Raw` (`gorm`);
  PHP `query`, `prepare` (text names `PDO`, `mysqli` or `wpdb`), `exec` (`PDO`), `select`,
  `insert`, `update`, `delete`, `statement`, `unprepared`, `raw` (`Support\Facades\DB`,
  `\DB::`, `use DB;`). The PHP gate is weak: a file that mentions `PDO`/`mysqli`/`wpdb`
  anywhere in code counts for every `->query(` in it. A generic name reads a literal only
  when it starts like a statement; a prose message that starts like DML and does not parse
  is "not read" (known limit, pinned by the realistic file of each language: 4 of 8 non-SQL
  calls with the same names give a diagnostic with the import, none without it).
  SQL after the context: for Go and PHP a literal that is argument 2 or 3 of an SQL call
  counts when it starts like a statement (`QueryContext(ctx, "…")`, pgx, sqlx `Get(&dest, "…")`,
  `mysqli_query($link, "…")`); a constant passed there counts too. `fmt.Sprintf` and
  `sprintf` around the SQL argument are run-time building, as are `+` / `.` / `%` /
  `.format(` / f-string holes / `$var` / `{$x}` / heredoc holes / `${}` in a plain template.
  Tagged templates (`sql`…``, `$queryRaw`…``) take `${}` as parameters when each hole
  stands where a value stands (after `= < > ( , + - * / %`, `VALUES`, `LIMIT`, `OFFSET`,
  `IN` (read as `IN (:p)`), `LIKE`, `BETWEEN`, `ANY`, `ALL`); a hole after `FROM`/`JOIN`/
  `INTO`/`UPDATE`, inside quotes or glued to a name is "built at run time". A tagged
  template that does not start like a statement is silent (Drizzle/Prisma fragments).
  Placeholders `?`, `??`, `%s`, `%d`, `%f`, `%(name)s`, `$1`, `@name` become `:p` before parsing
  (`params()`, shared). Not read: ORM query builders, SQLAlchemy expressions, DQL/JPQL-like
  languages, object arguments (`query({ text, values })`, `{ query: gql… }`), data flow
  beyond one constant of the same file, other files, `entityManager.query` of TypeORM and
  `cx_Oracle`/`@vercel/postgres` (not confirmed in documentation).
  Sources: sqlite3 docs.python.org/3/library/sqlite3.html; psycopg www.psycopg.org/docs/cursor.html;
  PyMySQL pymysql.readthedocs.io; mysql-connector dev.mysql.com/doc/connector-python;
  pyodbc github.com/mkleehammer/pyodbc/wiki/Cursor; python-oracledb python-oracledb.readthedocs.io;
  asyncpg magicstack.github.io/asyncpg; aiosqlite aiosqlite.omnilib.dev; databases
  github.com/encode/databases; SQLAlchemy docs.sqlalchemy.org/en/20/core/connections.html;
  Django docs.djangoproject.com/en/5.1/topics/db/sql/; pandas pandas.pydata.org read_sql;
  node-postgres node-postgres.com/apis/client; mysql2 sidorares.github.io/node-mysql2;
  better-sqlite3 github.com/WiseLibs/better-sqlite3/blob/master/docs/api.md; node-sqlite3
  github.com/TryGhost/node-sqlite3/wiki/API; knex knexjs.org/guide/raw.html; TypeORM
  typeorm.io/docs/data-source/data-source-api; Sequelize sequelize.org/docs/v6/core-concepts/raw-queries;
  postgres.js github.com/porsager/postgres; Neon github.com/neondatabase/serverless; Prisma
  prisma.io/docs/orm/prisma-client/using-raw-sql/raw-queries; database/sql pkg.go.dev/database/sql;
  sqlx pkg.go.dev/github.com/jmoiron/sqlx; pgx pkg.go.dev/github.com/jackc/pgx/v5; GORM
  gorm.io/docs/sql_builder.html; PDO, mysqli, pg_* php.net/manual; Doctrine DBAL and ORM
  doctrine-project.org; Laravel laravel.com/docs/12.x/database; wpdb developer.wordpress.org/reference/classes/wpdb.
- 2026-11-29, ticket 21 (shared tables from accesses): an access counts as naming a table,
  like a mapping or DDL. Two services on one database that both name a table (any mix of
  DDL/ORM mention and access, read or write) make the database scope `table` with that
  table in `tables`. An access belongs to a database by the rule that attributes tables:
  only when the service has exactly one relational datastore usage; a service with several
  contributes no access to any shared finding (the "uses several relational datastores"
  diagnostic is now also given when the service has accesses but no tables). Schemas
  follow the same rule as for tables: a schema counts only when both sides name one
  (`sales.orders` written by A, `orders` read by B: shared; `sales.orders` vs `crm.orders`:
  not). New field `SharedDatastore.writers` (`[{table, services}]`, empty not serialized):
  per shared table the sharing services that have a `write` access, sorted; tables only
  read have no entry. A DDL or ORM mention alone says nothing about reading or writing (a
  migration creates the table, an entity may be read-only): it names the table but never
  makes a writer. `disjoint_tables` additionally needs that no sharing service has an
  access diagnostic meaning "SQL exists that was not read" (built at run time, not read,
  either per-file limit): those diagnostics now mark the service as a gap like unreadable
  tables do. Names from accesses only extend what is shared; they never make a service's
  tables "known" for `disjoint_tables`. Limits: only complete SQL literals are read, so
  `writers` can miss writes done through ORM query builders or run-time SQL.
- 2026-11-29, ticket 28 (streamed JSON): `archguard services --format json` no longer holds
  the whole output as one string. When stdout is not a terminal it writes through
  `serde_json::to_writer_pretty` into a buffered stdout writer; the bytes are identical
  (pretty JSON and one final newline), a closed pipe is still not an error, other write
  failures exit 3. A terminal keeps the escaped string (`terminal_safe`). This fixes the
  ticket 24 review's finding "mixed in JSON mode" (482 MB against 324 MB in text mode:
  the difference was the output buffer). Only `services` changed. The dense case stays
  accepted: one statement with 1 million tokens (140 MB in sqlparser's tokenizer) is
  bounded by the 1 MiB per file limit, so the memory is capped per file and not
  reducible without replacing the tokenizer.
- 2026-11-30, ticket 18 (desktop attribution): the Database view uses the same attribution
  and schema rule as `archguard services`. `archguard-core` `relational_usages` (a service's
  relational usages, an unknown or engine-less datastore counts as relational; exactly one
  usage attributes tables, accesses and objects) and `schemas_match` (an unnamed schema
  matches any schema, two named ones must be equal) stand once next to `engine_has_tables`;
  the engine's attribution and the desktop's `single_store`/`orphan_services` call them.
  Consequences in the desktop: a datastore without engine gets a sub-item with its
  accesses; two databases on one server are two usages, so the service's accesses and
  objects stand under "tables without datastore" like those of a service with several
  datastores; `orders` and `sales.orders` are one access line with all writers counted, so
  the "N services write this table" warning no longer stays silent. The engine's output
  is unchanged.
- 2026-12-01, ticket 18 round 2 (desktop = CLI): the access lines group per (datastore,
  database) like `SharedDatastore` and count writers with `archguard-core` `table_uses`
  (with `Sharing`, moved from the engine): a table name is one line, its writers are those
  `archguard services` lists for a shared table, so `orders`, `sales.orders` and `crm.orders`
  are one table with three writers. Without a database name nothing warns, as in the CLI.
  Accesses are no longer fanned out over schemas: linear in the accesses.
