variable "is_public" {
  default = true
}

resource "aws_db_instance" "dynamic_db" {
  engine              = "postgres"
  publicly_accessible = var.is_public
}
