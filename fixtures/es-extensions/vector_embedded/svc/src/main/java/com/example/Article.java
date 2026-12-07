package com.example;

import java.util.List;
import org.springframework.data.elasticsearch.annotations.Document;
import org.springframework.data.elasticsearch.annotations.Field;
import org.springframework.data.elasticsearch.annotations.FieldType;

@Document(indexName = "articles")
public class Article {
    @Field(type = FieldType.Dense_Vector, dims = 384, similarity = "cosine")
    private float[] embedding;

    @Field(type = FieldType.Nested)
    private List<Author> authors;
}

class Author {
    @Field(type = FieldType.Text, analyzer = "german")
    private String name;

    @Field(type = FieldType.Keyword)
    private String country;
}
