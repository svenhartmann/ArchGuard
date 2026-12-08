# @PersonalData inside python comment
DOC = """
@SensitiveData inside triple-quoted string
"""

class Member:
    @PersonalData
    national_id: str = "NAT_SECRET_444"
