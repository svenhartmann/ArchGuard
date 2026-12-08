resource "aws_db_instance" "customers" {
  engine = "postgres"
  publicly_accessible = (
    true
  )
}

resource "aws_db_instance" "private_db" {
  engine              = "postgres"
  publicly_accessible = false
}

resource "google_sql_database_instance" "gcp_public" {
  database_version = "POSTGRES_15"
  settings {
    ip_configuration {
      ipv4_enabled = true
      authorized_networks {
        name  = "all"
        value = "0.0.0.0/0"
      }
    }
  }
}

resource "azurerm_postgresql_flexible_server" "az_public" {
  public_network_access_enabled = true
}

resource "azurerm_container_app" "portal" {
  name = "portal"
  ingress {
    external_enabled = true
  }
}

resource "google_cloud_run_v2_service" "public_run" {
  name = "public-run"
}

resource "google_cloud_run_v2_service_iam_member" "public_run_invoker" {
  name   = google_cloud_run_v2_service.public_run.name
  role   = "roles/run.invoker"
  member = "allUsers"
}

resource "aws_lb" "pub_lb" {
  name     = "pub-lb"
  internal = false
}

resource "aws_lb_target_group" "orders_tg" {
  name = "orders-tg"
}

resource "aws_lb_listener" "http" {
  load_balancer_arn = aws_lb.pub_lb.arn
  default_action {
    type             = "forward"
    target_group_arn = aws_lb_target_group.orders_tg.arn
  }
}

resource "aws_ecs_task_definition" "orders_task" {
  family = "orders"
  container_definitions = jsonencode([
    { name = "orders", image = "myorg/orders:1.0", environment = [] }
  ])
}

resource "aws_ecs_service" "orders" {
  name            = "orders"
  task_definition = aws_ecs_task_definition.orders_task.arn
  load_balancer {
    target_group_arn = aws_lb_target_group.orders_tg.arn
  }
}

resource "aws_apigatewayv2_api" "http_api" {
  name          = "public-api"
  protocol_type = "HTTP"
}

resource "aws_lambda_function" "fn_pub" {
  function_name = "fn-pub"
}

resource "aws_apigatewayv2_integration" "fn_int" {
  api_id          = aws_apigatewayv2_api.http_api.id
  integration_uri = aws_lambda_function.fn_pub.invoke_arn
}

resource "aws_security_group" "open_sg" {
  name = "open-sg"
  ingress {
    cidr_blocks = [
      "0.0.0.0/0",
    ]
  }
}

resource "aws_db_instance" "sg_exposed_db" {
  engine                 = "postgres"
  publicly_accessible    = false
  vpc_security_group_ids = [aws_security_group.open_sg.id]
}
