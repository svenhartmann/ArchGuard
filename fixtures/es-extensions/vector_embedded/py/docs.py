from opensearchpy import Document, KNNVector, Text

class ProductDoc(Document):
    title = Text()
    vector = KNNVector(dimension=512)

    class Index:
        name = "products-os"
