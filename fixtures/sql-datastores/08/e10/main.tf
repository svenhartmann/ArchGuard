resource "aws_db_instance" "main" {
  engine  = "sqlserver-ex"
  db_name = "shop"
}

resource "aws_elasticache_cluster" "cache" {
  engine = "memcached"
}

resource "aws_dynamodb_table" "kv" {
  name = "kv"
}

resource "azurerm_cosmosdb_account" "doc" {
  name = "doc"
}

resource "aws_ecs_task_definition" "mem" {
  family = "mem"
  container_definitions = jsonencode([
    {
      name  = "mem"
      image = "example/mem:1"
      environment = [
        { name = "DB_HOST", value = aws_db_instance.main.address },
        { name = "STORE_HOST", value = aws_elasticache_cluster.cache.cache_nodes },
      ]
    }
  ])
}

resource "aws_ecs_service" "mem" {
  name            = "mem"
  task_definition = aws_ecs_task_definition.mem.arn
}

resource "aws_ecs_task_definition" "dyn" {
  family = "dyn"
  container_definitions = jsonencode([
    {
      name  = "dyn"
      image = "example/dyn:1"
      environment = [
        { name = "DB_HOST", value = aws_db_instance.main.address },
        { name = "STORE_HOST", value = aws_dynamodb_table.kv.arn },
      ]
    }
  ])
}

resource "aws_ecs_service" "dyn" {
  name            = "dyn"
  task_definition = aws_ecs_task_definition.dyn.arn
}

resource "aws_ecs_task_definition" "cos" {
  family = "cos"
  container_definitions = jsonencode([
    {
      name  = "cos"
      image = "example/cos:1"
      environment = [
        { name = "DB_HOST", value = aws_db_instance.main.address },
        { name = "STORE_HOST", value = azurerm_cosmosdb_account.doc.endpoint },
      ]
    }
  ])
}

resource "aws_ecs_service" "cos" {
  name            = "cos"
  task_definition = aws_ecs_task_definition.cos.arn
}
