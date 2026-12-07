resource "ec_elasticsearch_project" "search" {
  name          = "shop-serverless"
  region_id     = "aws-eu-central-1"
  optimized_for = "vector"
}

resource "elasticstack_elasticsearch_index" "catalog" {
  name                = "catalog-v1"
  deletion_protection = false
  mapping_total_fields_limit = 500
  alias {
    name           = "catalog"
    is_write_index = true
  }
  mappings = jsonencode({
    dynamic = "strict"
    _source = { enabled = false }
    properties = {
      title = { type = "text", copy_to = ["all_text"] }
      all_text = { type = "text" }
      embedding = {
        type = "dense_vector"
        dims = 384
      }
    }
    runtime = {
      title_len = {
        type = "long"
        script = { source = "emit(doc['title'].size())" }
      }
    }
  })
}

resource "elasticstack_elasticsearch_index_template" "logs_tpl" {
  name           = "logs-template"
  index_patterns = ["logs-*"]
  priority       = 200
  data_stream {}
  template {
    lifecycle {}
    mappings = jsonencode({
      properties = {
        "@timestamp" = { type = "date" }
      }
    })
  }
}

resource "elasticstack_elasticsearch_data_stream" "logs" {
  name = "logs-shop"
}

resource "elasticstack_elasticsearch_synonyms_set" "shop_syns" {
  name = "shop-syns"
  synonyms_set {
    id       = "s1"
    synonyms = "tv, television"
  }
}
