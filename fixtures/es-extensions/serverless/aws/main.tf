resource "aws_opensearchserverless_collection" "vec" {
  name = "product-vectors"
  type = "VECTORSEARCH"
}
